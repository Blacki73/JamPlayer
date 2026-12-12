//! Text-XML (Spec §4) über `quick-xml`.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::{Element, XmlDocument, MAX_DEPTH};
use crate::error::{Error, Result};

fn xml_err(reader: &Reader<&[u8]>, msg: impl std::fmt::Display) -> Error {
    Error::invalid(
        format!("Text-XML (Byte {})", reader.buffer_position()),
        msg.to_string(),
    )
}

fn start_element(reader: &Reader<&[u8]>, s: &BytesStart<'_>) -> Result<Element> {
    let name = s.name().as_ref().to_owned();
    let mut el = Element::new(name);
    for a in s.attributes() {
        let a = a.map_err(|e| xml_err(reader, e))?;
        let key = a.key.as_ref().to_owned();
        let value = a
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|e| xml_err(reader, e))?
            .into_owned();
        el.attributes.push((key, value));
    }
    Ok(el)
}

fn close(stack: &mut [(Element, String)], roots: &mut Vec<Element>, el: Element) {
    match stack.last_mut() {
        Some((parent, _)) => parent.children.push(el),
        None => roots.push(el),
    }
}

/// Text, der nur aus Leerraum besteht, wird verworfen (Spec §4).
fn finish(mut el: Element, text: String) -> Element {
    if !text.trim().is_empty() {
        el.text = Some(text);
    }
    el
}

/// Liest ein Text-XML-Dokument in das Datenmodell.
///
/// Liefert die Liste der Elemente oberster Ebene: ACS3 hat genau eines, die Layouts in ACS2
/// Version 3 mehrere (Fragmente, Spec §4 v1.1; gültig, keine Warnung). Mindestens ein Element ist
/// erforderlich. Kommentare, Verarbeitungsanweisungen und die Deklaration werden ignoriert. Text
/// aus reinem Leerraum wird verworfen, sonstiger Text unverändert übernommen.
pub fn read_text_xml(text: &str) -> Result<XmlDocument> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = true;
    // Stapel aus (Element, gesammelter Text)
    let mut stack: Vec<(Element, String)> = Vec::new();
    let mut roots: Vec<Element> = Vec::new();

    loop {
        let ev = reader.read_event().map_err(|e| xml_err(&reader, e))?;
        match ev {
            Event::Start(s) => {
                if stack.len() >= MAX_DEPTH {
                    return Err(xml_err(
                        &reader,
                        format!("Verschachtelung tiefer als {MAX_DEPTH} Ebenen"),
                    ));
                }
                let el = start_element(&reader, &s)?;
                stack.push((el, String::new()));
            }
            Event::Empty(s) => {
                let el = start_element(&reader, &s)?;
                close(&mut stack, &mut roots, el);
            }
            Event::End(_) => {
                let (el, t) = stack
                    .pop()
                    .ok_or_else(|| xml_err(&reader, "End-Tag ohne Start-Tag"))?;
                close(&mut stack, &mut roots, finish(el, t));
            }
            Event::Text(t) => {
                let s = t.xml10_content();
                match stack.last_mut() {
                    Some((_, buf)) => buf.push_str(&s),
                    None if s.trim().is_empty() => {}
                    None => return Err(xml_err(&reader, "Text außerhalb des Wurzelelements")),
                }
            }
            Event::CData(t) => {
                let s: &str = &t;
                match stack.last_mut() {
                    Some((_, buf)) => buf.push_str(s),
                    None => return Err(xml_err(&reader, "CDATA außerhalb des Wurzelelements")),
                }
            }
            Event::GeneralRef(r) => {
                let name = r.to_string();
                let c = match name.as_str() {
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "amp" => Some('&'),
                    "apos" => Some('\''),
                    "quot" => Some('"'),
                    _ => r.resolve_char_ref().map_err(|e| xml_err(&reader, e))?,
                };
                let c =
                    c.ok_or_else(|| xml_err(&reader, format!("unbekannte Entität &{name};")))?;
                match stack.last_mut() {
                    Some((_, buf)) => buf.push(c),
                    None => return Err(xml_err(&reader, "Entität außerhalb des Wurzelelements")),
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(xml_err(
            &reader,
            "Dokument endet vor dem Schließen aller Elemente",
        ));
    }
    if roots.is_empty() {
        return Err(Error::invalid("Text-XML", "kein Element"));
    }
    Ok(XmlDocument {
        roots,
        warnings: Vec::new(),
    })
}

fn escape(s: &str, attr: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            '\n' if attr => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' if attr => out.push_str("&#9;"),
            c => out.push(c),
        }
    }
    out
}

/// Schreibt ein Element als Text-XML (UTF-8, Deklaration, Einrückung mit Tabulatoren).
///
/// Hinweis: Text aus reinem Leerraum geht beim Wiedereinlesen verloren (Spec §4).
pub fn write_text_xml(root: &Element) -> String {
    write_text_xml_fragment(std::slice::from_ref(root))
}

/// Schreibt mehrere Elemente oberster Ebene als Text-XML (Fragment wie in ACS2 Version 3).
pub fn write_text_xml_fragment(roots: &[Element]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n");
    for root in roots {
        write_el(&mut out, root, 0);
    }
    out
}

fn write_el(out: &mut String, el: &Element, depth: usize) {
    for _ in 0..depth {
        out.push('\t');
    }
    out.push('<');
    out.push_str(&el.name);
    for (k, v) in &el.attributes {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(&escape(v, true));
        out.push('"');
    }
    if el.text.is_none() && el.children.is_empty() {
        out.push_str("/>\r\n");
        return;
    }
    out.push('>');
    if let Some(t) = &el.text {
        out.push_str(&escape(t, false));
    }
    if !el.children.is_empty() {
        out.push_str("\r\n");
        for c in &el.children {
            write_el(out, c, depth + 1);
        }
        for _ in 0..depth {
            out.push('\t');
        }
    }
    out.push_str("</");
    out.push_str(&el.name);
    out.push_str(">\r\n");
}
