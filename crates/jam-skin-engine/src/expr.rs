//! Ausdrücke in Bindings (`docs/spec/skin-binding-expressions.md` v0.2, mit Ersatz-Rangfolge).
//!
//! Ein Ausdruck wird einmal übersetzt ([`Expression::parse`]) und dann beliebig oft mit einem
//! [`ExprContext`] ausgewertet. Neue Funktionen kommen in [`Func`] hinzu, neue Variablen in
//! [`Var`] und [`ExprContext`].

use std::fmt;

/// Wert eines Ausdrucks.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprValue {
    /// Ganzzahl (auch Wahrheitswerte: 1 = wahr, 0 = falsch).
    Int(i64),
    /// Gleitkommazahl.
    Float(f64),
    /// Zeichenkette.
    Text(String),
}

impl ExprValue {
    /// Wahrheitswert: Zahl ≠ 0 bzw. nicht leere Zeichenkette (§4, `If`).
    pub fn is_true(&self) -> bool {
        match self {
            ExprValue::Int(v) => *v != 0,
            ExprValue::Float(v) => *v != 0.0,
            ExprValue::Text(s) => !s.is_empty(),
        }
    }

    /// Als Ganzzahl: Gleitkommazahlen abgeschnitten, Text als Zahl gelesen (sonst 0).
    pub fn as_int(&self) -> i64 {
        match self {
            ExprValue::Int(v) => *v,
            ExprValue::Float(v) if v.is_finite() => v.trunc().clamp(-9.2e18, 9.2e18) as i64,
            ExprValue::Float(_) => 0,
            ExprValue::Text(s) => parse_number(s.trim()).map_or(0, |v| v.as_int()),
        }
    }

    /// Als Gleitkommazahl (Text als Zahl gelesen, sonst 0).
    pub fn as_float(&self) -> f64 {
        match self {
            ExprValue::Int(v) => *v as f64,
            ExprValue::Float(v) => *v,
            ExprValue::Text(s) => parse_number(s.trim()).map_or(0.0, |v| v.as_float()),
        }
    }

    fn bool(b: bool) -> Self {
        ExprValue::Int(i64::from(b))
    }
}

impl fmt::Display for ExprValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExprValue::Int(v) => write!(f, "{v}"),
            ExprValue::Float(v) => write!(f, "{v}"),
            ExprValue::Text(s) => f.write_str(s),
        }
    }
}

/// Belegung der Variablen (§3). Nicht belegte Variablen gelten als 0.
#[derive(Debug, Clone, PartialEq)]
pub struct ExprContext {
    /// `Value`: Eingangswert vom Provider.
    pub value: ExprValue,
    /// `ScrollDelta`
    pub scroll_delta: Option<ExprValue>,
    /// `CurrentValue`
    pub current_value: Option<ExprValue>,
    /// `Value1`…`Value9` (Eingänge von Operator-Providern, `skin-data-providers.md` §9.1);
    /// Index 0 = `Value1`, fehlende gelten als 0.
    pub inputs: Vec<ExprValue>,
}

impl ExprContext {
    /// Kontext nur mit `Value`.
    pub fn with_value(value: ExprValue) -> Self {
        ExprContext {
            value,
            scroll_delta: None,
            current_value: None,
            inputs: Vec::new(),
        }
    }
}

/// Fehler beim Übersetzen (§5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprError {
    /// Zeichenposition (Byte-Offset) im Ausdruck.
    pub pos: usize,
    /// Beschreibung.
    pub message: String,
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Stelle {}: {}", self.pos, self.message)
    }
}

impl std::error::Error for ExprError {}

/// Variablen (§3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Var {
    Value,
    ScrollDelta,
    CurrentValue,
    /// `Value1`…`Value9` (Index 0…8)
    Input(u8),
}

/// Funktionen (§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Func {
    If,
    Round,
    Abs,
    Log10,
}

impl Func {
    fn lookup(name: &str) -> Option<(Func, usize)> {
        let eq = |t: &str| name.eq_ignore_ascii_case(t);
        Some(if eq("if") {
            (Func::If, 3)
        } else if eq("round") {
            (Func::Round, 1)
        } else if eq("abs") {
            (Func::Abs, 1)
        } else if eq("log10") {
            (Func::Log10, 1)
        } else {
            return None;
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinOp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Add,
    Sub,
    Or,
    Xor,
    Mul,
    Div,
    IntDiv,
    Mod,
    And,
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Const(ExprValue),
    Var(Var),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Call(Func, Vec<Expr>),
}

/// Übersetzter Ausdruck.
#[derive(Debug, Clone, PartialEq)]
pub struct Expression {
    source: String,
    ast: Expr,
    relaxed: bool,
}

impl Expression {
    /// Übersetzt einen Ausdruck; Schlüsselwörter und Bezeichner ohne Beachtung der
    /// Groß-/Kleinschreibung, Leerraum bedeutungslos.
    ///
    /// Zuerst nach der Pascal-Rangfolge (§2); scheitert das, ein zweiter Versuch mit der
    /// Ersatz-Rangfolge aus dem Nachtrag v0.2 (Vergleiche binden stärker als `AND`, `OR`,
    /// `XOR`), siehe [`Expression::relaxed`]. Scheitern beide, gilt der Fehler des ersten.
    pub fn parse(source: &str) -> Result<Expression, ExprError> {
        let tokens = lex(source)?;
        let strict = Parser::run(tokens.clone(), false);
        let (ast, relaxed) = match strict {
            Ok(ast) => (ast, false),
            Err(e) => match Parser::run(tokens, true) {
                Ok(ast) => (ast, true),
                Err(_) => return Err(e),
            },
        };
        Ok(Expression {
            source: source.to_owned(),
            ast,
            relaxed,
        })
    }

    /// Nur mit der Ersatz-Rangfolge übersetzbar (Nachtrag v0.2, z. B. `Value > 0 AND
    /// Value < 39`); `--skin-report` gibt dafür einen Hinweis.
    pub fn relaxed(&self) -> bool {
        self.relaxed
    }

    /// Quelltext.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Wertet den Ausdruck aus. Division durch 0 und `MOD 0` ergeben 0 (§5).
    pub fn eval(&self, ctx: &ExprContext) -> ExprValue {
        eval(&self.ast, ctx)
    }
}

// ---------------------------------------------------------------------------- Lexer

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(ExprValue),
    Str(String),
    Ident(String),
    Op(&'static str),
    LParen,
    RParen,
    Comma,
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    pos: usize,
}

fn parse_number(s: &str) -> Option<ExprValue> {
    if s.is_empty() {
        return None;
    }
    if let Ok(v) = s.parse::<i64>() {
        return Some(ExprValue::Int(v));
    }
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(ExprValue::Float)
}

fn lex(src: &str) -> Result<Vec<Token>, ExprError> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let err = |pos: usize, m: &str| ExprError {
        pos,
        message: m.to_owned(),
    };
    while i < b.len() {
        let c = b[i];
        let start = i;
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let tok =
            if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                let text = &src[start..i];
                Tok::Num(parse_number(text).ok_or_else(|| err(start, "ungültige Zahl"))?)
            } else if c.is_ascii_alphabetic() || c == b'_' {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                Tok::Ident(src[start..i].to_owned())
            } else if c == b'\'' {
                // Zeichenkette '…' mit '' als Apostroph [UNBESTÄTIGT, §2]
                let mut s = String::new();
                i += 1;
                loop {
                    let Some(&ch) = b.get(i) else {
                        return Err(err(start, "Zeichenkette nicht abgeschlossen"));
                    };
                    if ch == b'\'' {
                        if b.get(i + 1) == Some(&b'\'') {
                            s.push('\'');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    let len = src[i..].chars().next().map_or(1, char::len_utf8);
                    s.push_str(&src[i..i + len]);
                    i += len;
                }
                Tok::Str(s)
            } else {
                let two = src.get(i..i + 2);
                let op: &'static str = match (two, c) {
                    (Some("<>"), _) => "<>",
                    (Some("<="), _) => "<=",
                    (Some(">="), _) => ">=",
                    (_, b'=') => "=",
                    (_, b'<') => "<",
                    (_, b'>') => ">",
                    (_, b'+') => "+",
                    (_, b'-') => "-",
                    (_, b'*') => "*",
                    (_, b'/') => "/",
                    (_, b'(') => "(",
                    (_, b')') => ")",
                    (_, b',') => ",",
                    _ => return Err(err(start, "unbekanntes Zeichen")),
                };
                i += op.len();
                match op {
                    "(" => Tok::LParen,
                    ")" => Tok::RParen,
                    "," => Tok::Comma,
                    o => Tok::Op(o),
                }
            };
        out.push(Token { tok, pos: start });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------- Parser

/// H2 (BUG-050): größte Schachtelungstiefe (Klammern, `not`, Vorzeichen, Funktionsaufrufe)
/// und größte Zahl zweistelliger Operationen eines Ausdrucks. Parser, Auswertung und Abbau
/// des Baums sind rekursiv; ohne Grenze lief der Stapel bei tausenden `(` über.
pub const MAX_DEPTH: usize = 64;
/// Siehe [`MAX_DEPTH`].
pub const MAX_NODES: usize = 1024;

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
    nodes: usize,
    /// Ersatz-Rangfolge (Nachtrag v0.2): `AND`, `OR`, `XOR` unterhalb der Vergleiche.
    relaxed: bool,
}

impl Parser {
    fn run(tokens: Vec<Token>, relaxed: bool) -> Result<Expr, ExprError> {
        let mut p = Parser {
            tokens,
            pos: 0,
            depth: 0,
            nodes: 0,
            relaxed,
        };
        let ast = p.expr()?;
        if let Some(t) = p.tokens.get(p.pos) {
            return Err(ExprError {
                pos: t.pos,
                message: format!("unerwartet: {:?}", t.tok),
            });
        }
        Ok(ast)
    }

    /// Ganzer Ausdruck: Pascal-Rangfolge = Vergleich; Ersatz-Rangfolge =
    /// UndTerm { (`OR` | `XOR`) UndTerm }, UndTerm = Vergleich { `AND` Vergleich }.
    fn expr(&mut self) -> Result<Expr, ExprError> {
        if !self.relaxed {
            return self.comparison();
        }
        let mut left = self.and_term()?;
        loop {
            let op = match self.keyword().as_deref() {
                Some("or") => BinOp::Or,
                Some("xor") => BinOp::Xor,
                _ => return Ok(left),
            };
            self.pos += 1;
            self.count_node()?;
            let right = self.and_term()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn and_term(&mut self) -> Result<Expr, ExprError> {
        let mut left = self.comparison()?;
        while self.keyword().as_deref() == Some("and") {
            self.pos += 1;
            self.count_node()?;
            let right = self.comparison()?;
            left = Expr::Bin(BinOp::And, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos).map(|t| &t.tok)
    }

    fn here(&self) -> usize {
        self.tokens
            .get(self.pos)
            .map_or_else(|| self.tokens.last().map_or(0, |t| t.pos + 1), |t| t.pos)
    }

    fn error<T>(&self, m: &str) -> Result<T, ExprError> {
        Err(ExprError {
            pos: self.here(),
            message: m.to_owned(),
        })
    }

    fn keyword(&self) -> Option<String> {
        match self.peek() {
            Some(Tok::Ident(s)) => Some(s.to_ascii_lowercase()),
            _ => None,
        }
    }

    fn comparison(&mut self) -> Result<Expr, ExprError> {
        let left = self.sum()?;
        let op = match self.peek() {
            Some(Tok::Op("=")) => BinOp::Eq,
            Some(Tok::Op("<>")) => BinOp::Ne,
            Some(Tok::Op("<")) => BinOp::Lt,
            Some(Tok::Op(">")) => BinOp::Gt,
            Some(Tok::Op("<=")) => BinOp::Le,
            Some(Tok::Op(">=")) => BinOp::Ge,
            _ => return Ok(left),
        };
        self.pos += 1;
        let right = self.sum()?;
        Ok(Expr::Bin(op, Box::new(left), Box::new(right)))
    }

    fn sum(&mut self) -> Result<Expr, ExprError> {
        let mut left = self.product()?;
        loop {
            let op = match (self.peek(), self.keyword().as_deref()) {
                (Some(Tok::Op("+")), _) => BinOp::Add,
                (Some(Tok::Op("-")), _) => BinOp::Sub,
                (_, Some("or")) if !self.relaxed => BinOp::Or,
                (_, Some("xor")) if !self.relaxed => BinOp::Xor,
                _ => return Ok(left),
            };
            self.pos += 1;
            self.count_node()?;
            let right = self.product()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn product(&mut self) -> Result<Expr, ExprError> {
        let mut left = self.unary()?;
        loop {
            let op = match (self.peek(), self.keyword().as_deref()) {
                (Some(Tok::Op("*")), _) => BinOp::Mul,
                (Some(Tok::Op("/")), _) => BinOp::Div,
                (_, Some("div")) => BinOp::IntDiv,
                (_, Some("mod")) => BinOp::Mod,
                (_, Some("and")) if !self.relaxed => BinOp::And,
                _ => return Ok(left),
            };
            self.pos += 1;
            self.count_node()?;
            let right = self.unary()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn count_node(&mut self) -> Result<(), ExprError> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return self.error("Ausdruck zu lang");
        }
        Ok(())
    }

    fn unary(&mut self) -> Result<Expr, ExprError> {
        if self.depth >= MAX_DEPTH {
            return self.error("Ausdruck zu tief geschachtelt");
        }
        self.depth += 1;
        let r = self.unary_inner();
        self.depth -= 1;
        r
    }

    fn unary_inner(&mut self) -> Result<Expr, ExprError> {
        if self.keyword().as_deref() == Some("not") {
            self.pos += 1;
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        if self.peek() == Some(&Tok::Op("-")) {
            self.pos += 1;
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if self.peek() == Some(&Tok::Op("+")) {
            // einstelliges Plus tolerant [UNBESTÄTIGT]
            self.pos += 1;
            return self.unary();
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, ExprError> {
        let Some(tok) = self.peek().cloned() else {
            return self.error("Operand fehlt");
        };
        match tok {
            Tok::Num(v) => {
                self.pos += 1;
                Ok(Expr::Const(v))
            }
            Tok::Str(s) => {
                self.pos += 1;
                Ok(Expr::Const(ExprValue::Text(s)))
            }
            Tok::LParen => {
                self.pos += 1;
                let e = self.expr()?;
                if self.peek() != Some(&Tok::RParen) {
                    return self.error("„)“ fehlt");
                }
                self.pos += 1;
                Ok(e)
            }
            Tok::Ident(name) => {
                let at = self.here();
                self.pos += 1;
                if self.peek() == Some(&Tok::LParen) {
                    let Some((f, arity)) = Func::lookup(&name) else {
                        return Err(ExprError {
                            pos: at,
                            message: format!("unbekannte Funktion „{name}“"),
                        });
                    };
                    self.pos += 1;
                    let mut args = Vec::new();
                    if self.peek() != Some(&Tok::RParen) {
                        loop {
                            args.push(self.expr()?);
                            if self.peek() == Some(&Tok::Comma) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if self.peek() != Some(&Tok::RParen) {
                        return self.error("„)“ fehlt");
                    }
                    self.pos += 1;
                    if args.len() != arity {
                        return Err(ExprError {
                            pos: at,
                            message: format!(
                                "„{name}“ erwartet {arity} Argument(e), nicht {}",
                                args.len()
                            ),
                        });
                    }
                    return Ok(Expr::Call(f, args));
                }
                let l = name.to_ascii_lowercase();
                let v = match l.as_str() {
                    "value" => Var::Value,
                    "scrolldelta" => Var::ScrollDelta,
                    "currentvalue" => Var::CurrentValue,
                    n if n.len() == 6
                        && n.starts_with("value")
                        && (b'1'..=b'9').contains(&n.as_bytes()[5]) =>
                    {
                        Var::Input(n.as_bytes()[5] - b'1')
                    }
                    _ => {
                        return Err(ExprError {
                            pos: at,
                            message: format!("unbekannter Bezeichner „{name}“"),
                        })
                    }
                };
                Ok(Expr::Var(v))
            }
            _ => self.error("Operand erwartet"),
        }
    }
}

// ---------------------------------------------------------------------------- Auswertung

fn eval(e: &Expr, ctx: &ExprContext) -> ExprValue {
    use ExprValue::{Float, Int, Text};
    match e {
        Expr::Const(v) => v.clone(),
        Expr::Var(Var::Value) => ctx.value.clone(),
        Expr::Var(Var::ScrollDelta) => ctx.scroll_delta.clone().unwrap_or(Int(0)),
        Expr::Var(Var::CurrentValue) => ctx.current_value.clone().unwrap_or(Int(0)),
        Expr::Var(Var::Input(k)) => ctx.inputs.get(usize::from(*k)).cloned().unwrap_or(Int(0)),
        // NOT ist logisch (§4): NOT 3 = 0, NOT 0 = 1
        Expr::Not(a) => ExprValue::bool(!eval(a, ctx).is_true()),
        Expr::Neg(a) => match eval(a, ctx) {
            Int(v) => Int(v.wrapping_neg()),
            Float(v) => Float(-v),
            t @ Text(_) => match t.as_float() {
                f if f.fract() == 0.0 => Int(t.as_int().wrapping_neg()),
                f => Float(-f),
            },
        },
        Expr::Call(f, args) => {
            let arg = |k: usize| eval(&args[k], ctx);
            match f {
                Func::If => {
                    if arg(0).is_true() {
                        arg(1)
                    } else {
                        arg(2)
                    }
                }
                Func::Abs => match arg(0) {
                    Int(v) => Int(v.wrapping_abs()),
                    v => Float(v.as_float().abs()),
                },
                // halbe Werte von der 0 weg [UNBESTÄTIGT, Rückfrage 39]
                Func::Round => match arg(0) {
                    Int(v) => Int(v),
                    v => Int(Float(v.as_float().round()).as_int()),
                },
                Func::Log10 => {
                    let v = arg(0).as_float();
                    if v > 0.0 {
                        Float(v.log10())
                    } else {
                        Float(0.0)
                    }
                }
            }
        }
        Expr::Bin(op, a, b) => binary(*op, eval(a, ctx), eval(b, ctx)),
    }
}

fn is_float(v: &ExprValue) -> bool {
    matches!(v, ExprValue::Float(_))
}

fn binary(op: BinOp, a: ExprValue, b: ExprValue) -> ExprValue {
    use ExprValue::{Float, Int, Text};
    match op {
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
            let ord = match (&a, &b) {
                (Text(x), Text(y)) => x.cmp(y),
                (Int(x), Int(y)) => x.cmp(y),
                _ => {
                    let (x, y) = (a.as_float(), b.as_float());
                    match x.partial_cmp(&y) {
                        Some(o) => o,
                        None => return Int(0),
                    }
                }
            };
            use std::cmp::Ordering::{Equal, Greater, Less};
            ExprValue::bool(match op {
                BinOp::Eq => ord == Equal,
                BinOp::Ne => ord != Equal,
                BinOp::Lt => ord == Less,
                BinOp::Gt => ord == Greater,
                BinOp::Le => ord != Greater,
                _ => ord != Less,
            })
        }
        BinOp::Add => match (&a, &b) {
            (Text(x), Text(y)) => Text(format!("{x}{y}")),
            (Int(x), Int(y)) => Int(x.wrapping_add(*y)),
            _ if is_float(&a) || is_float(&b) => Float(a.as_float() + b.as_float()),
            _ => Int(a.as_int().wrapping_add(b.as_int())),
        },
        BinOp::Sub => match (&a, &b) {
            (Int(x), Int(y)) => Int(x.wrapping_sub(*y)),
            _ if is_float(&a) || is_float(&b) => Float(a.as_float() - b.as_float()),
            _ => Int(a.as_int().wrapping_sub(b.as_int())),
        },
        BinOp::Mul => match (&a, &b) {
            (Int(x), Int(y)) => Int(x.wrapping_mul(*y)),
            _ if is_float(&a) || is_float(&b) => Float(a.as_float() * b.as_float()),
            _ => Int(a.as_int().wrapping_mul(b.as_int())),
        },
        // „/“ ist wie in Pascal die reelle Division [UNBESTÄTIGT, Rückfrage 39]
        BinOp::Div => {
            let y = b.as_float();
            if y == 0.0 {
                Int(0)
            } else {
                Float(a.as_float() / y)
            }
        }
        BinOp::IntDiv => {
            let y = b.as_int();
            if y == 0 {
                Int(0)
            } else {
                Int(a.as_int().wrapping_div(y))
            }
        }
        BinOp::Mod => {
            let y = b.as_int();
            if y == 0 {
                Int(0)
            } else {
                Int(a.as_int().wrapping_rem(y))
            }
        }
        BinOp::And => Int(a.as_int() & b.as_int()),
        BinOp::Or => Int(a.as_int() | b.as_int()),
        BinOp::Xor => Int(a.as_int() ^ b.as_int()),
    }
}
