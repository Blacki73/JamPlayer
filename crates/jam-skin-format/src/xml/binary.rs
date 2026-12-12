//! `BXML` (Spec §2) und `SXML` (Spec §3, §7).

use std::collections::HashMap;

use super::{Element, XmlDocument, MAX_DEPTH};
use crate::bytes::{len_u32, utf16_len, Reader, WriteLe};
use crate::error::{Error, Result, Warning};

fn check_kind(kind: u8, r: &Reader<'_>) -> Result<()> {
    if kind & !7 != 0 {
        return Err(r.invalid(format!("ungültiges Art-Byte {kind:#04X}")));
    }
    Ok(())
}

fn ascii_name(bytes: &[u8], r: &Reader<'_>) -> Result<String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| r.invalid("Name ist kein gültiges UTF-8"))
}

fn too_deep(r: &Reader<'_>) -> Error {
    r.invalid(format!("Verschachtelung tiefer als {MAX_DEPTH} Ebenen"))
}

// ---------------------------------------------------------------- BXML

/// Liest ein `BXML`-Dokument (ACS4).
///
/// BXML enthält genau ein Wurzelelement. Folgen danach weitere vollständige Elemente, werden sie
/// mit Warnung als weitere Elemente oberster Ebene gelesen (Spec §4, v1.1); sonstige Restbytes
/// sind ein Fehler.
pub fn read_bxml(data: &[u8]) -> Result<XmlDocument> {
    let mut r = Reader::new(data, "BXML");
    if r.bytes(4)? != b"BXML" {
        return Err(Error::invalid("BXML", "Signatur fehlt"));
    }
    let version = r.u32()?;
    if version != 1 {
        return Err(Error::invalid("BXML", format!("Version {version} statt 1")));
    }
    let mut roots = vec![bxml_element(&mut r, 0)?];
    while !r.is_empty() {
        let el = bxml_element(&mut r, 0).map_err(|e| e.within("Bytes nach dem Wurzelelement"))?;
        roots.push(el);
    }
    let mut warnings = Vec::new();
    if roots.len() != 1 {
        warnings.push(Warning::new(
            None,
            format!("BXML mit {} Elementen oberster Ebene", roots.len()),
        ));
    }
    Ok(XmlDocument { roots, warnings })
}

fn bxml_element(r: &mut Reader<'_>, depth: usize) -> Result<Element> {
    if depth >= MAX_DEPTH {
        return Err(too_deep(r));
    }
    let n = r.u16()? as usize;
    let raw = r.bytes(n)?;
    let name = ascii_name(raw, r)?;
    let kind = r.u8()?;
    check_kind(kind, r)?;
    let mut el = Element::new(name);
    if kind & 4 != 0 {
        let m = r.u32()? as usize;
        el.text = Some(r.utf16(m)?);
    }
    if kind & 1 != 0 {
        let k = r.u32()? as usize;
        if k > r.remaining() / 4 {
            return Err(r.invalid(format!("Attributanzahl {k} über Datenende")));
        }
        for _ in 0..k {
            let n = r.u16()? as usize;
            let raw = r.bytes(n)?;
            let an = ascii_name(raw, r)?;
            let m = r.u16()? as usize;
            let v = r.utf16(m)?;
            el.attributes.push((an, v));
        }
    }
    if kind & 2 != 0 {
        let c = r.u32()? as usize;
        if c > r.remaining() / 3 {
            return Err(r.invalid(format!("Kinderanzahl {c} über Datenende")));
        }
        for _ in 0..c {
            el.children.push(bxml_element(r, depth + 1)?);
        }
    }
    Ok(el)
}

/// Schreibt ein `BXML`-Dokument (für Tests und Umwandlungen; JamPlayer selbst schreibt SXML).
pub fn write_bxml(root: &Element) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    out.extend_from_slice(b"BXML");
    out.put_u32(1);
    bxml_write(&mut out, root)?;
    Ok(out)
}

fn put_name16(out: &mut Vec<u8>, name: &str) -> Result<()> {
    let n =
        u16::try_from(name.len()).map_err(|_| Error::invalid("BXML schreiben", "Name zu lang"))?;
    out.put_u16(n);
    out.extend_from_slice(name.as_bytes());
    Ok(())
}

fn bxml_write(out: &mut Vec<u8>, el: &Element) -> Result<()> {
    put_name16(out, &el.name)?;
    let kind = el.kind_byte();
    out.put_u8(kind);
    if let Some(t) = &el.text {
        out.put_u32(len_u32(utf16_len(t), "BXML-Text")?);
        out.put_utf16(t);
    }
    if kind & 1 != 0 {
        out.put_u32(len_u32(el.attributes.len(), "BXML-Attribute")?);
        for (k, v) in &el.attributes {
            put_name16(out, k)?;
            let m = u16::try_from(utf16_len(v)).map_err(|_| {
                Error::invalid(
                    "BXML schreiben",
                    format!("Attributwert „{k}“ länger als 65535 Einheiten"),
                )
            })?;
            out.put_u16(m);
            out.put_utf16(v);
        }
    }
    if kind & 2 != 0 {
        out.put_u32(len_u32(el.children.len(), "BXML-Kinder")?);
        for c in &el.children {
            bxml_write(out, c)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- SXML

fn varint(r: &mut Reader<'_>) -> Result<u32> {
    let mut v: u32 = 0;
    for i in 0..5 {
        let b = r.u8()?;
        if i == 4 && b > 0x0F {
            return Err(r.invalid("Varint größer als 32 Bit oder länger als 5 Bytes"));
        }
        v |= u32::from(b & 0x7F) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err(r.invalid("Varint länger als 5 Bytes"))
}

fn put_varint(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// Liest ein `SXML`-Dokument (ACS5). w ≠ 1 Elemente oberster Ebene werden mit Warnung gelesen.
pub fn read_sxml(data: &[u8]) -> Result<XmlDocument> {
    let mut r = Reader::new(data, "SXML");
    if r.bytes(4)? != b"SXML" {
        return Err(Error::invalid("SXML", "Signatur fehlt"));
    }
    let body_len = r.u32()? as usize;
    let _reserved = r.u32()?;
    let body = r
        .bytes(body_len)
        .map_err(|e| e.within("Rumpflänge R über Dateiende"))?;
    let mut t = Reader::new(r.rest(), "SXML-Namenstabelle");
    let count = varint(&mut t)? as usize;
    if count > t.remaining() {
        return Err(t.invalid(format!("Namensanzahl {count} über Datenende")));
    }
    let mut names = Vec::with_capacity(count);
    for _ in 0..count {
        let n = varint(&mut t)? as usize;
        let raw = t.bytes(n)?;
        names.push(ascii_name(raw, &t)?);
    }
    if !t.is_empty() {
        return Err(t.invalid(format!("{} Bytes nach der Namenstabelle", t.remaining())));
    }
    let mut b = Reader::new(body, "SXML-Rumpf");
    let w = varint(&mut b)? as usize;
    // Jedes Element belegt mindestens 2 Bytes.
    if w > b.remaining() / 2 {
        return Err(b.invalid(format!("Elementanzahl w = {w} über Rumpfende")));
    }
    let mut roots = Vec::new();
    for _ in 0..w {
        roots.push(sxml_element(&mut b, &names, 0)?);
    }
    if !b.is_empty() {
        return Err(b.invalid(format!(
            "Rumpf länger als die Elemente ({} Bytes übrig)",
            b.remaining()
        )));
    }
    let mut warnings = Vec::new();
    if w != 1 {
        // Nicht beobachtet; mit Warnung lesen (Spec §4, v1.1).
        warnings.push(Warning::new(
            None,
            format!("SXML mit {w} Elementen oberster Ebene (erwartet 1)"),
        ));
    }
    Ok(XmlDocument { roots, warnings })
}

fn name_at(names: &[String], r: &mut Reader<'_>) -> Result<String> {
    let i = varint(r)? as usize;
    names.get(i).cloned().ok_or_else(|| {
        r.invalid(format!(
            "Namensindex {i} außerhalb der Tabelle ({})",
            names.len()
        ))
    })
}

fn sxml_element(r: &mut Reader<'_>, names: &[String], depth: usize) -> Result<Element> {
    if depth >= MAX_DEPTH {
        return Err(too_deep(r));
    }
    let name = name_at(names, r)?;
    let kind = r.u8()?;
    check_kind(kind, r)?;
    let mut el = Element::new(name);
    if kind & 4 != 0 {
        let m = varint(r)? as usize;
        el.text = Some(r.utf16(m)?);
    }
    if kind & 1 != 0 {
        let k = varint(r)? as usize;
        if k > r.remaining() / 2 {
            return Err(r.invalid(format!("Attributanzahl {k} über Datenende")));
        }
        for _ in 0..k {
            let an = name_at(names, r)?;
            let m = varint(r)? as usize;
            let v = r.utf16(m)?;
            el.attributes.push((an, v));
        }
    }
    if kind & 2 != 0 {
        let c = varint(r)? as usize;
        if c > r.remaining() / 2 {
            return Err(r.invalid(format!("Kinderanzahl {c} über Datenende")));
        }
        for _ in 0..c {
            el.children.push(sxml_element(r, names, depth + 1)?);
        }
    }
    Ok(el)
}

/// Schreibt ein `SXML`-Dokument nach Spec §7: Namenstabelle in der Reihenfolge des ersten
/// Auftretens (Tiefensuche, Element vor seinen Attributen), Varints minimal, Feld bei Offset 8 = 0.
pub fn write_sxml(root: &Element) -> Result<Vec<u8>> {
    write_sxml_document(std::slice::from_ref(root))
}

/// Schreibt mehrere Elemente oberster Ebene als `SXML` (w = Anzahl); sonst wie [`write_sxml`].
pub fn write_sxml_document(roots: &[Element]) -> Result<Vec<u8>> {
    let mut names: Vec<&str> = Vec::new();
    let mut index: HashMap<&str, u32> = HashMap::new();
    let mut body = Vec::new();
    put_varint(&mut body, len_u32(roots.len(), "SXML-Elemente")?);
    for root in roots {
        sxml_write(&mut body, root, &mut names, &mut index)?;
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"SXML");
    out.put_u32(len_u32(body.len(), "SXML-Rumpf")?);
    out.put_u32(0);
    out.extend_from_slice(&body);
    put_varint(&mut out, len_u32(names.len(), "SXML-Namen")?);
    for n in names {
        put_varint(&mut out, len_u32(n.len(), "SXML-Name")?);
        out.extend_from_slice(n.as_bytes());
    }
    Ok(out)
}

fn intern<'a>(
    name: &'a str,
    names: &mut Vec<&'a str>,
    index: &mut HashMap<&'a str, u32>,
) -> Result<u32> {
    if let Some(&i) = index.get(name) {
        return Ok(i);
    }
    let i = len_u32(names.len(), "SXML-Namen")?;
    names.push(name);
    index.insert(name, i);
    Ok(i)
}

fn sxml_write<'a>(
    out: &mut Vec<u8>,
    el: &'a Element,
    names: &mut Vec<&'a str>,
    index: &mut HashMap<&'a str, u32>,
) -> Result<()> {
    let ni = intern(&el.name, names, index)?;
    put_varint(out, ni);
    let kind = el.kind_byte();
    out.put_u8(kind);
    if let Some(t) = &el.text {
        put_varint(out, len_u32(utf16_len(t), "SXML-Text")?);
        out.put_utf16(t);
    }
    if kind & 1 != 0 {
        put_varint(out, len_u32(el.attributes.len(), "SXML-Attribute")?);
        for (k, v) in &el.attributes {
            let ai = intern(k, names, index)?;
            put_varint(out, ai);
            put_varint(out, len_u32(utf16_len(v), "SXML-Wert")?);
            out.put_utf16(v);
        }
    }
    if kind & 2 != 0 {
        put_varint(out, len_u32(el.children.len(), "SXML-Kinder")?);
        for c in &el.children {
            sxml_write(out, c, names, index)?;
        }
    }
    Ok(())
}
