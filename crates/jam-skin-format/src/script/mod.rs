//! Skin-Skripte im Format `FSXMLBIN` (Spec `skin-script.md`).
//!
//! Zwei Ebenen:
//! - [`Node`]: generischer Knotenbaum, verlustfrei lesbar und schreibbar ([`read_fsxml`],
//!   [`write_fsxml`]), inkl. Attributzeile mit Maskierung.
//! - [`Program`]: typisierter Syntaxbaum (Routinen, Anweisungen, Ausdrucksbäume nach Pascal-Vorrang),
//!   erzeugt mit [`Program::from_node`]. Ein Interpreter ist nicht Teil dieses Crates.

mod ast;
mod expr;
pub mod source;

pub use ast::{
    CaseBranch, ConstDecl, Designator, DesignatorPart, Ident, ParamGroup, Program, Routine,
    RoutineKind, Statement, VarGroup,
};
pub use expr::{BinaryOp, Expr, NumberValue, UnaryOp};

use crate::bytes::{len_u32, utf16_len, Reader, WriteLe};
use crate::error::{Error, Result};

/// Größte erlaubte Verschachtelungstiefe von Knoten (Schutz vor Stapelüberlauf).
pub const MAX_DEPTH: usize = 256;

/// Quellposition `Zeile:Spalte` (1-basiert; nur für Meldungen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pos {
    /// Zeile.
    pub line: u32,
    /// Spalte.
    pub column: u32,
}

impl Pos {
    /// Parst `Zeile:Spalte`.
    pub fn parse(s: &str) -> Option<Pos> {
        let (l, c) = s.split_once(':')?;
        Some(Pos {
            line: l.trim().parse().ok()?,
            column: c.trim().parse().ok()?,
        })
    }
}

impl std::fmt::Display for Pos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// Knoten des generischen Syntaxbaums.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Node {
    /// Knotentyp (z. B. `program`, `expr`, `op`).
    pub name: String,
    /// Attribute der Attributzeile in Reihenfolge (Werte entmaskiert).
    pub attributes: Vec<(String, String)>,
    /// Kinder.
    pub children: Vec<Node>,
}

impl Node {
    /// Neuer Knoten ohne Attribute.
    pub fn new(name: impl Into<String>) -> Self {
        Node {
            name: name.into(),
            ..Node::default()
        }
    }

    /// Fügt ein Attribut hinzu (Builder).
    #[must_use]
    pub fn attr(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((key.into(), value.into()));
        self
    }

    /// Fügt ein Kind hinzu (Builder).
    #[must_use]
    pub fn child(mut self, c: Node) -> Self {
        self.children.push(c);
        self
    }

    /// Wert eines Attributs.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Attribut `text`.
    pub fn text(&self) -> Option<&str> {
        self.get("text")
    }

    /// Attribut `pos` als Position.
    pub fn pos(&self) -> Option<Pos> {
        self.get("pos").and_then(Pos::parse)
    }

    /// Attributzeile in Dateiform (maskiert).
    pub fn attribute_line(&self) -> String {
        format_attribute_line(&self.attributes)
    }
}

/// Parst eine Attributzeile `schlüssel="wert" schlüssel="wert"` und entmaskiert die Werte.
///
/// Leerraum zwischen den Paaren wird toleriert. Fehler bei fehlendem `=`, fehlenden
/// Anführungszeichen oder unbekannten Zeichenreferenzen.
pub fn parse_attribute_line(line: &str) -> Result<Vec<(String, String)>> {
    let err = |msg: &str| Error::invalid(format!("Attributzeile „{line}“"), msg);
    let mut out = Vec::new();
    let mut rest = line;
    loop {
        rest = rest.trim_start_matches(' ');
        if rest.is_empty() {
            return Ok(out);
        }
        let eq = rest.find('=').ok_or_else(|| err("„=“ fehlt"))?;
        let key = &rest[..eq];
        if key.is_empty() || key.contains([' ', '"']) {
            return Err(err("ungültiger Schlüssel"));
        }
        rest = rest[eq + 1..]
            .strip_prefix('"')
            .ok_or_else(|| err("öffnendes Anführungszeichen fehlt"))?;
        let end = rest
            .find('"')
            .ok_or_else(|| err("schließendes Anführungszeichen fehlt"))?;
        let value = unescape(&rest[..end]).ok_or_else(|| err("ungültige Zeichenreferenz"))?;
        out.push((key.to_owned(), value));
        rest = &rest[end + 1..];
        if !rest.is_empty() && !rest.starts_with(' ') {
            return Err(err("Leerzeichen nach Wert fehlt"));
        }
    }
}

/// Entmaskiert `&#N;`, `&#xH;`, `&lt; &gt; &amp; &quot; &apos;`; `None` bei Fehlern.
fn unescape(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let end = rest.find(';')?;
        let ent = &rest[..end];
        let c = match ent {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let num = ent.strip_prefix('#')?;
                let v = match num.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok()?,
                    None => num.parse::<u32>().ok()?,
                };
                char::from_u32(v)?
            }
        };
        out.push(c);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// Bildet eine Attributzeile; `& < > "` werden als numerische Referenzen maskiert (Spec §1).
pub fn format_attribute_line(attrs: &[(String, String)]) -> String {
    let mut out = String::new();
    for (i, (k, v)) in attrs.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(k);
        out.push_str("=\"");
        for c in v.chars() {
            match c {
                '&' => out.push_str("&#38;"),
                '<' => out.push_str("&#60;"),
                '>' => out.push_str("&#62;"),
                '"' => out.push_str("&#34;"),
                c => out.push(c),
            }
        }
        out.push('"');
    }
    out
}

/// Liest eine `FSXMLBIN`-Ressource als generischen Knotenbaum.
pub fn read_fsxml(data: &[u8]) -> Result<Node> {
    let mut r = Reader::new(data, "FSXMLBIN");
    if r.bytes(8)? != b"FSXMLBIN" {
        return Err(Error::invalid("FSXMLBIN", "Signatur fehlt"));
    }
    let root = read_node(&mut r, 0)?;
    if !r.is_empty() {
        return Err(r.invalid(format!("{} Bytes nach dem Wurzelknoten", r.remaining())));
    }
    Ok(root)
}

fn read_node(r: &mut Reader<'_>, depth: usize) -> Result<Node> {
    if depth >= MAX_DEPTH {
        return Err(r.invalid(format!("Verschachtelung tiefer als {MAX_DEPTH} Ebenen")));
    }
    let n = r.u16()? as usize;
    let name = r.utf16(n)?;
    let m = r.u16()? as usize;
    let line = r.utf16(m)?;
    let attributes =
        parse_attribute_line(&line).map_err(|e| e.within(&format!("Knoten „{name}“")))?;
    let c = r.u32()? as usize;
    // Jeder Knoten belegt mindestens 2 + 2 + 4 Bytes.
    if c > r.remaining() / 8 {
        return Err(r.invalid(format!("Knoten „{name}“: Kinderzahl {c} über Datenende")));
    }
    let mut children = Vec::with_capacity(c);
    for _ in 0..c {
        children.push(read_node(r, depth + 1)?);
    }
    Ok(Node {
        name,
        attributes,
        children,
    })
}

/// Schreibt einen Knotenbaum als `FSXMLBIN`.
pub fn write_fsxml(root: &Node) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    out.extend_from_slice(b"FSXMLBIN");
    write_node(&mut out, root)?;
    Ok(out)
}

fn write_node(out: &mut Vec<u8>, n: &Node) -> Result<()> {
    let too_long = |what: &str| {
        Error::invalid(
            format!("Knoten „{}“", n.name),
            format!("{what} länger als 65535 UTF-16-Einheiten"),
        )
    };
    let nl = u16::try_from(utf16_len(&n.name)).map_err(|_| too_long("Name"))?;
    out.put_u16(nl);
    out.put_utf16(&n.name);
    let line = n.attribute_line();
    let ll = u16::try_from(utf16_len(&line)).map_err(|_| too_long("Attributzeile"))?;
    out.put_u16(ll);
    out.put_utf16(&line);
    out.put_u32(len_u32(n.children.len(), "Kinderzahl")?);
    for c in &n.children {
        write_node(out, c)?;
    }
    Ok(())
}

/// Liest eine Skriptressource direkt als typisiertes Programm.
pub fn read_program(data: &[u8]) -> Result<Program> {
    Program::from_node(&read_fsxml(data)?)
}
