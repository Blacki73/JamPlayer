//! Ausdrücke: Umwandlung der flachen `expr`-Tokenfolge in einen Baum (Spec §2, „Ausdrucksauswertung“).

use super::ast::Designator;
use super::{Node, Pos};
use crate::error::{Error, Result};

/// Größte Tiefe eines Ausdrucksbaums (Schutz vor Stapelüberlauf bei Auswertung und Freigabe).
pub const MAX_EXPR_DEPTH: usize = 256;

/// Zahlenwert eines Literals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumberValue {
    /// Ganzzahl (dezimal oder hexadezimal mit `$`).
    Int(i64),
    /// Gleitkommazahl.
    Float(f64),
}

/// Einstelliger Operator (Vorrangstufe 1, rechtsassoziativ).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    /// `not`
    Not,
    /// `unminus` (bzw. `-` an Operandenposition)
    Neg,
    /// `+` an Operandenposition
    Plus,
}

/// Zweistelliger Operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    /// `*`
    Mul,
    /// `/` (liefert immer Gleitkomma)
    Div,
    /// `div` (Ganzzahldivision)
    IntDiv,
    /// `mod`
    Mod,
    /// `and`
    And,
    /// `shl`
    Shl,
    /// `shr`
    Shr,
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `or`
    Or,
    /// `xor`
    Xor,
    /// `=`
    Eq,
    /// `<>`
    Ne,
    /// `<`
    Lt,
    /// `>`
    Gt,
    /// `<=`
    Le,
    /// `>=`
    Ge,
    /// `in`
    In,
    /// `is`
    Is,
}

impl BinaryOp {
    /// Aus dem Operatortext (Groß-/Kleinschreibung egal).
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "*" => BinaryOp::Mul,
            "/" => BinaryOp::Div,
            "div" => BinaryOp::IntDiv,
            "mod" => BinaryOp::Mod,
            "and" => BinaryOp::And,
            "shl" => BinaryOp::Shl,
            "shr" => BinaryOp::Shr,
            "+" => BinaryOp::Add,
            "-" => BinaryOp::Sub,
            "or" => BinaryOp::Or,
            "xor" => BinaryOp::Xor,
            "=" => BinaryOp::Eq,
            "<>" => BinaryOp::Ne,
            "<" => BinaryOp::Lt,
            ">" => BinaryOp::Gt,
            "<=" => BinaryOp::Le,
            ">=" => BinaryOp::Ge,
            "in" => BinaryOp::In,
            "is" => BinaryOp::Is,
            _ => return None,
        })
    }

    /// Vorrangstufe nach Spec (2 = multiplikativ, 3 = additiv, 4 = Vergleich); kleiner bindet stärker.
    pub fn precedence(self) -> u8 {
        use BinaryOp::*;
        match self {
            Mul | Div | IntDiv | Mod | And | Shl | Shr => 2,
            Add | Sub | Or | Xor => 3,
            Eq | Ne | Lt | Gt | Le | Ge | In | Is => 4,
        }
    }
}

/// Ausdrucksbaum.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Zahlenliteral.
    Number {
        /// Originaltext.
        text: String,
        /// Wert.
        value: NumberValue,
        /// Position.
        pos: Option<Pos>,
    },
    /// Zeichenkettenliteral (bereits ohne Anführungszeichen, `''` aufgelöst).
    Str {
        /// Wert.
        value: String,
        /// Position.
        pos: Option<Pos>,
    },
    /// Designator (Variable, Eigenschaft, Aufruf).
    Designator(Designator),
    /// Einstellige Operation.
    Unary {
        /// Operator.
        op: UnaryOp,
        /// Operand.
        operand: Box<Expr>,
        /// Position des Operators.
        pos: Option<Pos>,
    },
    /// Zweistellige Operation.
    Binary {
        /// Operator.
        op: BinaryOp,
        /// Linker Operand.
        lhs: Box<Expr>,
        /// Rechter Operand.
        rhs: Box<Expr>,
        /// Position des Operators.
        pos: Option<Pos>,
    },
}

impl Expr {
    /// Tiefe des Baums (ein Blatt hat Tiefe 1; Argumente von Designatoren zählen mit).
    pub fn depth(&self) -> usize {
        match self {
            Expr::Number { .. } | Expr::Str { .. } => 1,
            Expr::Designator(d) => {
                1 + d
                    .parts
                    .iter()
                    .flat_map(|p| p.args.iter())
                    .map(Expr::depth)
                    .max()
                    .unwrap_or(0)
            }
            Expr::Unary { operand, .. } => 1 + operand.depth(),
            Expr::Binary { lhs, rhs, .. } => 1 + lhs.depth().max(rhs.depth()),
        }
    }
}

fn err(pos: Option<Pos>, msg: impl Into<String>) -> Error {
    let ctx = match pos {
        Some(p) => format!("Skript, Position {p}"),
        None => "Skript".to_owned(),
    };
    Error::invalid(ctx, msg)
}

/// Parst ein Zahlenliteral (`20`, `0.5`, `$FF99DDFF`, `1e3`).
pub fn parse_number(text: &str) -> Option<NumberValue> {
    let t = text.trim();
    if let Some(h) = t.strip_prefix('$') {
        let v = u64::from_str_radix(h, 16).ok()?;
        return i64::try_from(v).ok().map(NumberValue::Int);
    }
    if let Ok(v) = t.parse::<i64>() {
        return Some(NumberValue::Int(v));
    }
    if t.contains(['.', 'e', 'E']) && t.starts_with(|c: char| c.is_ascii_digit()) {
        return t.parse::<f64>().ok().map(NumberValue::Float);
    }
    None
}

/// Parst ein Pascal-Zeichenkettenliteral mit Anführungszeichen (`'It''s'`, auch `'a'#13'b'`).
pub fn parse_string_literal(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('\'') {
            // Abschnitt in Anführungszeichen; '' = '
            let mut chars = r.char_indices().peekable();
            let mut end = None;
            while let Some((i, c)) = chars.next() {
                if c == '\'' {
                    if matches!(chars.peek(), Some((_, '\''))) {
                        out.push('\'');
                        chars.next();
                    } else {
                        end = Some(i);
                        break;
                    }
                } else {
                    out.push(c);
                }
            }
            rest = &r[end? + 1..];
        } else {
            let r = rest.strip_prefix('#')?;
            let len = r
                .find(|c: char| !(c.is_ascii_hexdigit() || c == '$'))
                .unwrap_or(r.len());
            let num = &r[..len];
            let v = match num.strip_prefix('$') {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => num.parse::<u32>().ok()?,
            };
            out.push(char::from_u32(v)?);
            rest = &r[len..];
        }
    }
    Some(out)
}

enum StackOp {
    Paren(Option<Pos>),
    Unary(UnaryOp, Option<Pos>),
    Binary(BinaryOp, Option<Pos>),
}

/// Ausgabestapel mit Tiefenangabe je Teilbaum.
struct Output(Vec<(Expr, usize)>);

impl Output {
    fn push(&mut self, e: Expr, depth: usize, pos: Option<Pos>) -> Result<()> {
        if depth > MAX_EXPR_DEPTH {
            return Err(err(
                pos,
                format!("Ausdruck tiefer als {MAX_EXPR_DEPTH} Ebenen"),
            ));
        }
        self.0.push((e, depth));
        Ok(())
    }

    fn apply(&mut self, op: StackOp) -> Result<()> {
        match op {
            StackOp::Paren(pos) => Err(err(pos, "unausgeglichene Klammer „(“")),
            StackOp::Unary(op, pos) => {
                let (a, d) = self.0.pop().ok_or_else(|| err(pos, "Operand fehlt"))?;
                self.push(
                    Expr::Unary {
                        op,
                        operand: Box::new(a),
                        pos,
                    },
                    d + 1,
                    pos,
                )
            }
            StackOp::Binary(op, pos) => {
                let (b, db) = self.0.pop().ok_or_else(|| err(pos, "Operand fehlt"))?;
                let (a, da) = self.0.pop().ok_or_else(|| err(pos, "Operand fehlt"))?;
                self.push(
                    Expr::Binary {
                        op,
                        lhs: Box::new(a),
                        rhs: Box::new(b),
                        pos,
                    },
                    da.max(db) + 1,
                    pos,
                )
            }
        }
    }
}

/// Wandelt einen `expr`-Knoten (flache Infix-Tokenfolge) per Shunting-Yard in einen Baum.
pub(crate) fn expr_from_node(node: &Node) -> Result<Expr> {
    let npos = node.pos();
    if node.name != "expr" {
        return Err(err(
            npos,
            format!("„expr“ erwartet, „{}“ gefunden", node.name),
        ));
    }
    let mut out = Output(Vec::new());
    let mut ops: Vec<StackOp> = Vec::new();
    let mut expect_operand = true;
    for tok in &node.children {
        let pos = tok.pos().or(npos);
        let operand = match tok.name.as_str() {
            "number" => {
                let text = tok.text().unwrap_or("");
                let value = parse_number(text)
                    .ok_or_else(|| err(pos, format!("ungültige Zahl „{text}“")))?;
                Some(Expr::Number {
                    text: text.to_owned(),
                    value,
                    pos: tok.pos(),
                })
            }
            "string" => {
                let text = tok.text().unwrap_or("");
                let value = parse_string_literal(text)
                    .ok_or_else(|| err(pos, format!("ungültiges Zeichenkettenliteral {text}")))?;
                Some(Expr::Str {
                    value,
                    pos: tok.pos(),
                })
            }
            "dsgn" => Some(Expr::Designator(Designator::from_node(tok)?)),
            // Tolerant: verschachteltes `expr` wie ein geklammerter Operand.
            "expr" => Some(expr_from_node(tok)?),
            "op" => None,
            other => {
                return Err(err(
                    pos,
                    format!("unbekannter Knotentyp „{other}“ im Ausdruck"),
                ))
            }
        };
        if let Some(e) = operand {
            if !expect_operand {
                return Err(err(pos, "Operator zwischen zwei Operanden fehlt"));
            }
            let d = e.depth();
            out.push(e, d, pos)?;
            expect_operand = false;
            continue;
        }
        let text = tok.text().unwrap_or("");
        let lower = text.to_ascii_lowercase();
        match lower.as_str() {
            "(" => {
                if !expect_operand {
                    return Err(err(pos, "„(“ nach einem Operanden"));
                }
                ops.push(StackOp::Paren(pos));
            }
            ")" => {
                if expect_operand {
                    return Err(err(pos, "Operand vor „)“ fehlt"));
                }
                loop {
                    match ops.pop() {
                        Some(StackOp::Paren(_)) => break,
                        Some(op) => out.apply(op)?,
                        None => return Err(err(pos, "unausgeglichene Klammer „)“")),
                    }
                }
            }
            "not" | "unminus" => {
                if !expect_operand {
                    return Err(err(
                        pos,
                        format!("einstelliger Operator „{text}“ nach Operand"),
                    ));
                }
                let op = if lower == "not" {
                    UnaryOp::Not
                } else {
                    UnaryOp::Neg
                };
                ops.push(StackOp::Unary(op, pos));
            }
            "-" | "+" if expect_operand => {
                let op = if lower == "-" {
                    UnaryOp::Neg
                } else {
                    UnaryOp::Plus
                };
                ops.push(StackOp::Unary(op, pos));
            }
            _ => {
                let op = BinaryOp::parse(text)
                    .ok_or_else(|| err(pos, format!("unbekannter Operator „{text}“")))?;
                if expect_operand {
                    return Err(err(pos, format!("Operand vor „{text}“ fehlt")));
                }
                while let Some(top) = ops.last() {
                    let pop = match top {
                        StackOp::Paren(_) => false,
                        StackOp::Unary(..) => true,
                        StackOp::Binary(t, _) => t.precedence() <= op.precedence(),
                    };
                    if !pop {
                        break;
                    }
                    if let Some(top) = ops.pop() {
                        out.apply(top)?;
                    }
                }
                ops.push(StackOp::Binary(op, pos));
                expect_operand = true;
            }
        }
    }
    if expect_operand {
        return Err(err(npos, "Ausdruck leer oder endet mit Operator"));
    }
    while let Some(op) = ops.pop() {
        out.apply(op)?;
    }
    match (out.0.pop(), out.0.is_empty()) {
        (Some((e, _)), true) => Ok(e),
        _ => Err(err(npos, "Ausdruck nicht vollständig reduzierbar")),
    }
}
