//! Testfälle aus docs/spec/skin-binary-xml.md.

mod common;
use common::fuzz;

use jam_skin_format::xml::XmlDocument;
use jam_skin_format::xml::{
    read_any, read_bxml, read_sxml, read_text_xml, write_bxml, write_sxml, write_sxml_document,
    write_text_xml, write_text_xml_fragment, Element, ImageSet, XmlEncoding,
};
use jam_skin_format::{Resource, ResourceKind, Skin};

/// Genau ein Element oberster Ebene, keine Warnungen.
fn one(doc: jam_skin_format::Result<XmlDocument>) -> Element {
    let doc = doc.unwrap();
    assert!(doc.warnings.is_empty(), "{:?}", doc.warnings);
    doc.into_single_root().unwrap()
}

fn sample() -> Element {
    Element::new("layout")
        .attr("ID", "Main")
        .attr("leer", "")
        .child(Element::new("leer0"))
        .child(Element::new("nurAttr").attr("a", "1"))
        .child(
            Element::new("kinder")
                .child(Element::new("x"))
                .child(Element::new("y").attr("b", "<&>\"'")),
        )
        .child(
            Element::new("beides")
                .attr("k", "v")
                .child(Element::new("z")),
        )
        .child(Element::new("text").with_text("Привет 🎵"))
        .child(
            Element::new("textAttr")
                .attr("dpi", "96")
                .with_text("Name.Skin"),
        )
}

/// Text-XML von Hand, wie in ACS3 (Tabulatoren, Deklaration).
const TEXT: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<layout ID=\"Main\" leer=\"\">\n\t<leer0/>\n\t<nurAttr a=\"1\"/>\n\t<kinder>\n\t\t<x/>\n\t\t<y b=\"&lt;&amp;&gt;&quot;'\"/>\n\t</kinder>\n\t<beides k=\"v\">\n\t\t<z/>\n\t</beides>\n\t<text>Привет 🎵</text>\n\t<textAttr dpi=\"96\">Name.Skin</textAttr>\n</layout>\n";

#[test]
fn same_document_three_encodings() {
    let el = sample();
    let t = one(read_text_xml(TEXT));
    assert_eq!(t, el);
    let b = one(read_bxml(&write_bxml(&el).unwrap()));
    assert_eq!(b, el);
    let s = one(read_sxml(&write_sxml(&el).unwrap()));
    assert_eq!(s, el);
    let (enc, a) = read_any(TEXT.as_bytes()).unwrap();
    assert_eq!((enc, one(Ok(a))), (XmlEncoding::Text, el.clone()));
    assert_eq!(
        read_any(&write_sxml(&el).unwrap()).unwrap().0,
        XmlEncoding::Sxml
    );
    assert_eq!(
        read_any(&write_bxml(&el).unwrap()).unwrap().0,
        XmlEncoding::Bxml
    );
    // Text-XML-Schreiber
    assert_eq!(one(read_text_xml(&write_text_xml(&el))), el);
}

#[test]
fn all_kind_values() {
    let el = sample();
    let mut kinds: Vec<u8> = Vec::new();
    fn walk(e: &Element, k: &mut Vec<u8>) {
        k.push(e.kind_byte());
        for c in &e.children {
            walk(c, k);
        }
    }
    walk(&el, &mut kinds);
    for k in 0..=5u8 {
        assert!(kinds.contains(&k), "Art {k} fehlt");
    }
}

#[test]
fn bxml_layout_by_hand() {
    // <a x="é">Hi</a>, Art 5: Text vor Attributen
    let mut d = b"BXML".to_vec();
    d.extend_from_slice(&1u32.to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.push(b'a');
    d.push(5);
    d.extend_from_slice(&2u32.to_le_bytes());
    d.extend_from_slice(&[b'H', 0, b'i', 0]);
    d.extend_from_slice(&1u32.to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.push(b'x');
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&[0xE9, 0]);
    let e = one(read_bxml(&d));
    assert_eq!(e, Element::new("a").attr("x", "é").with_text("Hi"));
    assert_eq!(write_bxml(&e).unwrap(), d);
}

#[test]
fn sxml_layout_by_hand_and_name_table_order() {
    let e = Element::new("imageSet").child(Element::new("image").attr("dpi", "96").with_text("A"));
    let d = write_sxml(&e).unwrap();
    let mut exp = b"SXML".to_vec();
    let body = [
        1u8, // w
        0, 2, 1, // imageSet, Art 2, 1 Kind
        1, 5, 1, b'A', 0, // image, Art 5, Text "A"
        1, 2, 2, b'9', 0, b'6', 0, // 1 Attribut: dpi = "96"
    ];
    exp.extend_from_slice(&(body.len() as u32).to_le_bytes());
    exp.extend_from_slice(&0u32.to_le_bytes());
    exp.extend_from_slice(&body);
    exp.push(3);
    for n in ["imageSet", "image", "dpi"] {
        exp.push(n.len() as u8);
        exp.extend_from_slice(n.as_bytes());
    }
    assert_eq!(d, exp);
}

#[test]
fn sxml_multibyte_varints() {
    let long: String = "ж".repeat(200);
    let mut el = Element::new("root").attr("v", long.clone());
    for i in 0..130 {
        el.children.push(Element::new(format!("c{i}")));
    }
    let d = write_sxml(&el).unwrap();
    let back = one(read_sxml(&d));
    assert_eq!(back, el);
    assert_eq!(back.get_attr("v").unwrap().chars().count(), 200);
    assert_eq!(write_sxml(&back).unwrap(), d, "bytegleich");
}

#[test]
fn sxml_errors() {
    let el = sample();
    let d = write_sxml(&el).unwrap();
    let r = u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize;
    // unbekanntes Art-Bit: Art-Byte der Wurzel liegt bei 12 + 1 (w) + 1 (Index)
    let mut bad = d.clone();
    bad[14] |= 8;
    assert!(read_sxml(&bad).is_err());
    // Namensindex außerhalb
    let mut bad = d.clone();
    bad[13] = 0x7F;
    assert!(read_sxml(&bad).is_err());
    // Rumpflänge falsch
    for delta in [-1i64, 1] {
        let mut bad = d.clone();
        bad[4..8].copy_from_slice(&((r as i64 + delta) as u32).to_le_bytes());
        assert!(read_sxml(&bad).is_err(), "R{delta:+}");
    }
    // Text über das Dateiende
    let t = write_sxml(&Element::new("a").with_text("abc")).unwrap();
    let mut bad = t.clone();
    bad[15] = 100; // Textlänge
    assert!(read_sxml(&bad).is_err());
    // übergroße Zähler / Varint mit mehr als 5 Bytes
    let mut v = b"SXML".to_vec();
    let body = [1u8, 0, 2, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&body);
    v.extend_from_slice(&[1, 1, b'a']);
    assert!(read_sxml(&v).is_err());
    let mut v = b"SXML".to_vec();
    let body = [0x80u8, 0x80, 0x80, 0x80, 0x80, 0x01];
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&body);
    v.extend_from_slice(&[0]);
    let e = read_sxml(&v).unwrap_err();
    assert!(e.to_string().contains("Varint"), "{e}");
    // w-Zähler größer als der Rumpf
    let mut v = b"SXML".to_vec();
    let body = [0xFFu8, 0xFF, 0x03, 0, 0];
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&body);
    v.extend_from_slice(&[1, 1, b'a']);
    assert!(read_sxml(&v).is_err());
}

#[test]
fn sxml_w_not_one_is_a_warning() {
    // zwei Wurzeln (v1.1: mit Warnung lesen)
    let mut v = b"SXML".to_vec();
    let body = [2u8, 0, 0, 0, 0];
    v.extend_from_slice(&(body.len() as u32).to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&body);
    v.extend_from_slice(&[1, 1, b'a']);
    let doc = read_sxml(&v).unwrap();
    assert_eq!(doc.roots, vec![Element::new("a"), Element::new("a")]);
    assert_eq!(doc.warnings.len(), 1);
    assert!(doc.clone().into_single_root().is_err());
    // Schreiber für mehrere Elemente erzeugt dieselben Bytes
    assert_eq!(write_sxml_document(&doc.roots).unwrap(), v);
    // w = 0
    let empty = write_sxml_document(&[]).unwrap();
    let doc = read_sxml(&empty).unwrap();
    assert!(doc.roots.is_empty());
    assert_eq!(doc.warnings.len(), 1);
}

#[test]
fn bxml_trailing_element_is_a_warning() {
    let mut d = write_bxml(&Element::new("a")).unwrap();
    let second = write_bxml(&Element::new("b").attr("x", "1")).unwrap();
    d.extend_from_slice(&second[8..]);
    let doc = read_bxml(&d).unwrap();
    assert_eq!(doc.roots.len(), 2);
    assert_eq!(doc.roots[1].name, "b");
    assert_eq!(doc.warnings.len(), 1);
}

#[test]
fn bxml_errors() {
    let d = write_bxml(&sample()).unwrap();
    let mut bad = d.clone();
    bad[4] = 2; // Version
    assert!(read_bxml(&bad).is_err());
    let mut bad = d.clone();
    bad.push(0);
    assert!(read_bxml(&bad).is_err());
    let mut bad = d.clone();
    bad[8 + 2 + 6] = 0x10; // Art-Byte der Wurzel „layout“
    assert!(read_bxml(&bad).is_err());
}

#[test]
fn deep_nesting_is_rejected_without_overflow() {
    let mut el = Element::new("x");
    for _ in 0..300 {
        el = Element::new("x").child(el);
    }
    let d = write_sxml(&el).unwrap();
    assert!(read_sxml(&d).is_err());
    let b = write_bxml(&el).unwrap();
    assert!(read_bxml(&b).is_err());
    let t = "<x>".repeat(300) + &"</x>".repeat(300);
    assert!(read_text_xml(&t).is_err());
}

#[test]
fn text_xml_errors_and_whitespace() {
    assert!(read_text_xml("<a><b></a>").is_err());
    // v1.1: mehrere Elemente oberster Ebene sind gültig (ACS2-v3-Fragmente)
    let doc = read_text_xml("<a/><b x=\"1\">t</b>").unwrap();
    assert!(doc.warnings.is_empty());
    assert_eq!(
        doc.roots,
        vec![
            Element::new("a"),
            Element::new("b").attr("x", "1").with_text("t")
        ]
    );
    assert_eq!(
        read_text_xml(&write_text_xml_fragment(&doc.roots)).unwrap(),
        doc
    );
    assert!(read_text_xml("<?xml version=\"1.0\"?><!-- nur Kommentar -->").is_err());
    assert!(read_text_xml("<a/>Text").is_err());
    assert!(read_text_xml("").is_err());
    assert!(read_text_xml("<a>").is_err());
    let e = one(read_text_xml("<a>\n\t  \n<b>  x </b></a>"));
    assert_eq!(e.text, None);
    assert_eq!(e.children[0].text.as_deref(), Some("  x "));
    let e = one(read_text_xml("<a v=\"&#1046;&#x416;\">&lt;&#65;</a>"));
    assert_eq!(e.get_attr("v"), Some("ЖЖ"));
    assert_eq!(e.text.as_deref(), Some("<A"));
}

fn skin_with_images(names: &[&str]) -> Skin {
    let mut s = Skin::new(None);
    for n in names {
        s.resources.push(Resource {
            kind: ResourceKind::Image,
            name: (*n).into(),
            data: vec![],
        });
    }
    s
}

#[test]
fn image_sets() {
    let one = ImageSet::from_element(
        &Element::new("imageSet")
            .child(Element::new("image").attr("dpi", "96").with_text("B.Skin")),
    )
    .unwrap();
    assert_eq!(one.select(192).unwrap().image, "B.Skin");
    let four_el = Element::new("imageSet")
        .child(Element::new("image").attr("dpi", "96").with_text("B.Skin"))
        .child(
            Element::new("image")
                .attr("dpi", "120")
                .with_text("B.Skin-120"),
        )
        .child(
            Element::new("image")
                .attr("dpi", "144")
                .with_text("B.Skin-144"),
        )
        .child(
            Element::new("image")
                .attr("dpi", "192")
                .with_text("B.Skin-192"),
        );
    let four = ImageSet::from_element(&four_el).unwrap();
    assert_eq!(four.to_element(), four_el);
    assert_eq!(four.select(96).unwrap().dpi, 96);
    assert_eq!(four.select(130).unwrap().dpi, 144);
    assert_eq!(four.select(300).unwrap().dpi, 192);
    assert_eq!(four.select(72).unwrap().dpi, 96);
    // SXML-Round-Trip
    let back = self::one(read_sxml(&write_sxml(&four_el).unwrap()));
    assert_eq!(ImageSet::from_element(&back).unwrap(), four);
    // fehlende Zielressource → Warnung
    let s = skin_with_images(&["B.Skin", "B.Skin-120", "B.Skin-192"]);
    let w = four.check(&s, "B.Skin");
    assert_eq!(w.len(), 1);
    assert!(w[0].message.contains("B.Skin-144"));
    // ACS4-Namen mit .img
    let s = skin_with_images(&["B.Skin.img"]);
    assert!(one.check(&s, "B.Skin.imgset").is_empty());
    // Fehler
    assert!(ImageSet::from_element(&Element::new("layout")).is_err());
    assert!(ImageSet::from_element(
        &Element::new("imageSet").child(Element::new("image").with_text("x"))
    )
    .is_err());
    assert!(ImageSet::from_element(
        &Element::new("imageSet").child(Element::new("image").attr("dpi", "x").with_text("x"))
    )
    .is_err());
}

#[test]
fn xml_fuzz_never_panics() {
    let el = sample();
    fuzz(&write_sxml(&el).unwrap(), 1, read_sxml);
    fuzz(&write_bxml(&el).unwrap(), 1, read_bxml);
    fuzz(TEXT.as_bytes(), 1, read_any);
}
