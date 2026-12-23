//! Pascal-artiger Quelltext ↔ FSXMLBIN-Knotenbaum (Spec `skin-script.md` §2, §4).
//!
//! - [`compile`]: eigener Parser Quelltext → Knotenbaum nach §2, Positionen `pos`/`pos1` als
//!   `Zeile:Spalte` (1-basiert). Fehler mit Zeile, Spalte und Meldung ([`SourceError`]).
//! - [`to_source`]: Knotenbaum → lesbarer Quelltext, einheitlich mit zwei Leerzeichen
//!   eingerückt. Kommentare und Formatierung sind im Baum nicht enthalten.
//! - [`highlight`]: Token-Arten für die Syntaxhervorhebung (auch Kommentare).
//! - [`strip_positions`]: Baum ohne `pos`/`pos1` für Strukturvergleiche (Round-Trip).
//!
//! Positionen [UNBESTÄTIGT, Bezugspunkt]: Blätter (`name`, `ident`, `type`, `node`, `number`,
//! `string`, `op`) tragen die Spalte **hinter** dem Token (das Beispiel `text="Execute"
//! pos="1:18"` in §1 passt zu `procedure Execute` ab Spalte 1); `expr` trägt `pos` = Anfang und
//! `pos1` = Spalte hinter dem letzten Token.
//!
//! Nicht beobachtete Anweisungen in den Knotenformen der Übergangslösung (Rückfrage 75):
//! `whilestmt`, `repeatstmt`, `forstmt` mit `text="downto"`, `casestmt` mit `elsestmt`.

use super::Node;

/// Fehler im Quelltext.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError {
    /// Zeile (1-basiert).
    pub line: u32,
    /// Spalte (1-basiert, in Zeichen).
    pub column: u32,
    /// Meldung.
    pub message: String,
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for SourceError {}

/// Art eines Tokens (Syntaxhervorhebung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// Schlüsselwort (`begin`, `if`, `div`, …)
    Keyword,
    /// Bezeichner
    Ident,
    /// Zahl
    Number,
    /// Zeichenkette (auch `#13`)
    Str,
    /// Kommentar (`{…}`, `(*…*)`, `//…`)
    Comment,
    /// Operator oder Satzzeichen
    Symbol,
    /// nicht lesbares Zeichen bzw. nicht abgeschlossenes Literal/Kommentar
    Error,
}

/// Token mit Lage im Quelltext (Byte-Bereich `start..end`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// Art
    pub kind: TokenKind,
    /// Anfang (Byte)
    pub start: usize,
    /// Ende (Byte, ausschließlich)
    pub end: usize,
}

/// Reservierte Wörter.
pub const KEYWORDS: &[&str] = &[
    "and",
    "array",
    "begin",
    "case",
    "const",
    "div",
    "do",
    "downto",
    "else",
    "end",
    "exit",
    "finally",
    "for",
    "function",
    "if",
    "in",
    "is",
    "mod",
    "not",
    "of",
    "or",
    "procedure",
    "repeat",
    "shl",
    "shr",
    "then",
    "to",
    "try",
    "until",
    "var",
    "while",
    "with",
    "xor",
];

fn is_keyword(w: &str) -> bool {
    KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(w))
}

// ---------- Lexer ----------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Num(String),
    Str(String),
    Sym(&'static str),
    Eof,
}

#[derive(Debug, Clone)]
struct Lexed {
    tok: Tok,
    /// Anfang (Zeile, Spalte)
    at: (u32, u32),
    /// Spalte hinter dem Token (gleiche Zeile)
    end: (u32, u32),
}

const SYMBOLS: &[&str] = &[
    ":=", "<=", ">=", "<>", "..", "(", ")", "[", "]", ",", ";", ":", ".", "+", "-", "*", "/", "=",
    "<", ">", "@", "^",
];

struct Scanner<'a> {
    src: &'a str,
    i: usize,
    line: u32,
    col: u32,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        Scanner {
            src,
            i: 0,
            line: 1,
            col: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.i..].chars().next()
    }

    fn peek2(&self) -> Option<char> {
        let mut c = self.src[self.i..].chars();
        c.next();
        c.next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.i += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn pos(&self) -> (u32, u32) {
        (self.line, self.col)
    }

    /// Kommentar ab der aktuellen Stelle überspringen; `Some(abgeschlossen)` bei Kommentar.
    fn comment(&mut self) -> Option<bool> {
        match (self.peek(), self.peek2()) {
            (Some('{'), _) => {
                self.bump();
                loop {
                    match self.bump() {
                        Some('}') => return Some(true),
                        Some(_) => {}
                        None => return Some(false),
                    }
                }
            }
            (Some('('), Some('*')) => {
                self.bump();
                self.bump();
                loop {
                    match self.bump() {
                        Some('*') if self.peek() == Some(')') => {
                            self.bump();
                            return Some(true);
                        }
                        Some(_) => {}
                        None => return Some(false),
                    }
                }
            }
            (Some('/'), Some('/')) => {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.bump();
                }
                Some(true)
            }
            _ => None,
        }
    }

    /// Zeichenkette ab `'` oder `#` (zusammenhängend, `''` = `'`); `Err` bei offenem Ende.
    fn string(&mut self) -> Result<String, String> {
        let start = self.i;
        loop {
            match self.peek() {
                Some('\'') => {
                    self.bump();
                    loop {
                        match self.peek() {
                            Some('\'') => {
                                self.bump();
                                if self.peek() == Some('\'') {
                                    self.bump();
                                } else {
                                    break;
                                }
                            }
                            // Zeilenende nicht verbrauchen (Hervorhebung der Folgezeile)
                            Some('\n') | None => {
                                return Err("Zeichenkette nicht abgeschlossen".into())
                            }
                            Some(_) => {
                                self.bump();
                            }
                        }
                    }
                }
                Some('#') => {
                    self.bump();
                    let hex = self.peek() == Some('$');
                    if hex {
                        self.bump();
                    }
                    let mut n = 0;
                    while self.peek().is_some_and(|c| {
                        if hex {
                            c.is_ascii_hexdigit()
                        } else {
                            c.is_ascii_digit()
                        }
                    }) {
                        self.bump();
                        n += 1;
                    }
                    if n == 0 {
                        return Err("Zeichencode nach „#“ fehlt".into());
                    }
                }
                _ => break,
            }
        }
        Ok(self.src[start..self.i].to_owned())
    }

    fn number(&mut self) -> String {
        let start = self.i;
        if self.peek() == Some('$') {
            self.bump();
            while self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                self.bump();
            }
            return self.src[start..self.i].to_owned();
        }
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
        }
        if self.peek() == Some('.') && self.peek2().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let rest = &self.src[self.i + 1..];
            let digits = rest.trim_start_matches(['+', '-']);
            if digits.starts_with(|c: char| c.is_ascii_digit()) {
                self.bump();
                if matches!(self.peek(), Some('+' | '-')) {
                    self.bump();
                }
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.bump();
                }
            }
        }
        self.src[start..self.i].to_owned()
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn lex(src: &str) -> Result<Vec<Lexed>, SourceError> {
    let mut s = Scanner::new(src);
    let mut out = Vec::new();
    let fail = |at: (u32, u32), m: &str| SourceError {
        line: at.0,
        column: at.1,
        message: m.to_owned(),
    };
    loop {
        while s.peek().is_some_and(char::is_whitespace) {
            s.bump();
        }
        let at = s.pos();
        let Some(c) = s.peek() else { break };
        if let Some(closed) = s.comment() {
            if !closed {
                return Err(fail(at, "Kommentar nicht abgeschlossen"));
            }
            continue;
        }
        let tok = if is_ident_start(c) {
            let start = s.i;
            while s.peek().is_some_and(is_ident_char) {
                s.bump();
            }
            Tok::Ident(src[start..s.i].to_owned())
        } else if c.is_ascii_digit()
            || (c == '$' && s.peek2().is_some_and(|d| d.is_ascii_hexdigit()))
        {
            Tok::Num(s.number())
        } else if c == '\'' || c == '#' {
            Tok::Str(s.string().map_err(|m| fail(at, &m))?)
        } else if let Some(sym) = SYMBOLS.iter().find(|x| src[s.i..].starts_with(**x)) {
            for _ in 0..sym.len() {
                s.bump();
            }
            Tok::Sym(sym)
        } else {
            return Err(fail(at, &format!("unerwartetes Zeichen „{c}“")));
        };
        out.push(Lexed {
            tok,
            at,
            end: s.pos(),
        });
    }
    let at = s.pos();
    out.push(Lexed {
        tok: Tok::Eof,
        at,
        end: at,
    });
    Ok(out)
}

/// Token-Arten für die Syntaxhervorhebung; liest auch fehlerhaften Text bis zum Ende.
pub fn highlight(src: &str) -> Vec<Span> {
    let mut s = Scanner::new(src);
    let mut out = Vec::new();
    loop {
        while s.peek().is_some_and(char::is_whitespace) {
            s.bump();
        }
        let start = s.i;
        let Some(c) = s.peek() else { break };
        let kind = if let Some(closed) = s.comment() {
            if closed {
                TokenKind::Comment
            } else {
                TokenKind::Error
            }
        } else if is_ident_start(c) {
            while s.peek().is_some_and(is_ident_char) {
                s.bump();
            }
            if is_keyword(&src[start..s.i]) {
                TokenKind::Keyword
            } else {
                TokenKind::Ident
            }
        } else if c.is_ascii_digit()
            || (c == '$' && s.peek2().is_some_and(|d| d.is_ascii_hexdigit()))
        {
            s.number();
            TokenKind::Number
        } else if c == '\'' || c == '#' {
            match s.string() {
                Ok(_) => TokenKind::Str,
                Err(_) => {
                    // bis zum Zeilenende als Fehler
                    while s.peek().is_some_and(|c| c != '\n') {
                        s.bump();
                    }
                    TokenKind::Error
                }
            }
        } else if let Some(sym) = SYMBOLS.iter().find(|x| src[s.i..].starts_with(**x)) {
            for _ in 0..sym.len() {
                s.bump();
            }
            TokenKind::Symbol
        } else {
            s.bump();
            TokenKind::Error
        };
        out.push(Span {
            kind,
            start,
            end: s.i,
        });
    }
    out
}

/// Wert eines Zeichenkettenliterals (`'It''s'`, `'a'#13'b'`), `None` bei ungültigem Literal.
pub fn string_value(literal: &str) -> Option<String> {
    super::expr::parse_string_literal(literal)
}

/// Enthält der Quelltext Kommentare? (Sie gehen beim Speichern als Syntaxbaum verloren.)
pub fn has_comments(src: &str) -> bool {
    highlight(src).iter().any(|s| s.kind == TokenKind::Comment)
}

// ---------- Parser ----------

fn leaf(name: &str, text: &str, end: (u32, u32)) -> Node {
    Node::new(name)
        .attr("text", text)
        .attr("pos", format!("{}:{}", end.0, end.1))
}

fn with(name: &str, children: Vec<Node>) -> Node {
    let mut n = Node::new(name);
    n.children = children;
    n
}

/// Größte Verschachtelung von Anweisungen/Ausdrücken beim Parsen.
const MAX_NEST: usize = 200;

struct Parser {
    toks: Vec<Lexed>,
    k: usize,
    depth: usize,
}

type PResult<T> = Result<T, SourceError>;

impl Parser {
    fn cur(&self) -> &Lexed {
        &self.toks[self.k.min(self.toks.len() - 1)]
    }

    fn fail<T>(&self, msg: impl Into<String>) -> PResult<T> {
        let at = self.cur().at;
        Err(SourceError {
            line: at.0,
            column: at.1,
            message: msg.into(),
        })
    }

    fn describe(&self) -> String {
        match &self.cur().tok {
            Tok::Ident(s) | Tok::Num(s) | Tok::Str(s) => format!("„{s}“"),
            Tok::Sym(s) => format!("„{s}“"),
            Tok::Eof => "Textende".into(),
        }
    }

    fn is_word(&self, w: &str) -> bool {
        matches!(&self.cur().tok, Tok::Ident(s) if s.eq_ignore_ascii_case(w))
    }

    fn is_sym(&self, s: &str) -> bool {
        matches!(&self.cur().tok, Tok::Sym(x) if *x == s)
    }

    fn word(&mut self, w: &str) -> PResult<()> {
        if self.is_word(w) {
            self.k += 1;
            Ok(())
        } else {
            self.fail(format!("„{w}“ erwartet, {} gefunden", self.describe()))
        }
    }

    fn sym(&mut self, s: &str) -> PResult<()> {
        if self.is_sym(s) {
            self.k += 1;
            Ok(())
        } else {
            self.fail(format!("„{s}“ erwartet, {} gefunden", self.describe()))
        }
    }

    /// Bezeichner (kein Schlüsselwort); liefert Text und Ende.
    fn ident(&mut self, what: &str) -> PResult<(String, (u32, u32))> {
        match &self.cur().tok {
            Tok::Ident(s) if !is_keyword(s) => {
                let r = (s.clone(), self.cur().end);
                self.k += 1;
                Ok(r)
            }
            _ => self.fail(format!("{what} erwartet, {} gefunden", self.describe())),
        }
    }

    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_NEST {
            return self.fail(format!(
                "zu tief verschachtelt (mehr als {MAX_NEST} Ebenen)"
            ));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn program(&mut self) -> PResult<Node> {
        let mut children = Vec::new();
        let mut main = None;
        loop {
            if self.cur().tok == Tok::Eof {
                break;
            }
            if main.is_some() {
                return self.fail(format!(
                    "nach dem Hauptblock „end.“ folgt nichts mehr ({} gefunden)",
                    self.describe()
                ));
            }
            if self.is_word("const") {
                self.k += 1;
                let mut any = false;
                while matches!(&self.cur().tok, Tok::Ident(s) if !is_keyword(s)) {
                    let (n, end) = self.ident("Name der Konstante")?;
                    self.sym("=")?;
                    let e = self.expr()?;
                    self.sym(";")?;
                    children.push(with("const", vec![leaf("ident", &n, end), e]));
                    any = true;
                }
                if !any {
                    return self.fail("Name der Konstante erwartet");
                }
            } else if self.is_word("procedure") || self.is_word("function") {
                children.push(self.routine()?);
            } else if self.is_word("begin") {
                main = Some(self.compound()?);
                self.sym(".")?;
            } else if self.is_word("var") {
                return self.fail(
                    "globale Variablen sind im Syntaxbaum nicht vorgesehen (nur in Routinen)",
                );
            } else {
                return self.fail(format!(
                    "„const“, „procedure“, „function“ oder „begin“ erwartet, {} gefunden",
                    self.describe()
                ));
            }
        }
        children.push(main.unwrap_or_else(|| Node::new("compoundstmt")));
        children.push(Node::new("types"));
        Ok(with("program", children))
    }

    fn var_group(&mut self) -> PResult<Node> {
        let mut names = Vec::new();
        loop {
            let (n, end) = self.ident("Name")?;
            names.push(leaf("ident", &n, end));
            if self.is_sym(",") {
                self.k += 1;
            } else {
                break;
            }
        }
        self.sym(":")?;
        let (t, end) = self.ident("Typname")?;
        names.push(leaf("type", &t, end));
        Ok(with("var", names))
    }

    fn routine(&mut self) -> PResult<Node> {
        self.enter()?;
        let is_fn = self.is_word("function");
        self.k += 1;
        let (name, end) = self.ident("Name der Routine")?;
        let mut children = vec![leaf("name", &name, end)];
        if self.is_sym("(") {
            self.k += 1;
            let mut params = Vec::new();
            while !self.is_sym(")") {
                if self.is_word("var") {
                    self.k += 1;
                    params.push(Node::new("varparams"));
                } else if self.is_word("const") || self.is_word("out") {
                    // ohne Knoten im Baum (wie Wertübergabe)
                    self.k += 1;
                }
                params.push(self.var_group()?);
                if self.is_sym(";") {
                    self.k += 1;
                } else if !self.is_sym(")") {
                    return self.fail(format!(
                        "„;“ oder „)“ erwartet, {} gefunden",
                        self.describe()
                    ));
                }
            }
            self.k += 1;
            children.push(with("parameters", params));
        }
        if is_fn {
            self.sym(":")?;
            let (t, end) = self.ident("Ergebnistyp")?;
            children.push(leaf("type", &t, end));
        }
        self.sym(";")?;
        loop {
            if self.is_word("var") {
                self.k += 1;
                let mut any = false;
                while matches!(&self.cur().tok, Tok::Ident(s) if !is_keyword(s)) {
                    children.push(self.var_group()?);
                    self.sym(";")?;
                    any = true;
                }
                if !any {
                    return self.fail("Variablenname erwartet");
                }
            } else if self.is_word("procedure") || self.is_word("function") {
                children.push(self.routine()?);
            } else if self.is_word("const") {
                return self.fail("lokale Konstanten sind im Syntaxbaum nicht vorgesehen");
            } else {
                break;
            }
        }
        if !self.is_word("begin") {
            return self.fail(format!(
                "„var“, „procedure“, „function“ oder „begin“ erwartet, {} gefunden",
                self.describe()
            ));
        }
        children.push(self.compound()?);
        self.sym(";")?;
        self.leave();
        Ok(with(if is_fn { "function" } else { "procedure" }, children))
    }

    fn compound(&mut self) -> PResult<Node> {
        self.word("begin")?;
        let stmts = self.stmt_list(&["end"])?;
        self.word("end")?;
        Ok(with("compoundstmt", stmts))
    }

    /// Anweisungen bis zu einem der Wörter `until` (nicht verbraucht), getrennt durch `;`.
    fn stmt_list(&mut self, until: &[&str]) -> PResult<Vec<Node>> {
        let mut out = Vec::new();
        loop {
            while self.is_sym(";") {
                self.k += 1;
            }
            if until.iter().any(|w| self.is_word(w)) {
                break;
            }
            if self.cur().tok == Tok::Eof {
                return self.fail(format!("„{}“ erwartet, Textende gefunden", until[0]));
            }
            out.push(self.stmt()?);
            if !self.is_sym(";") && !until.iter().any(|w| self.is_word(w)) {
                return self.fail(format!(
                    "„;“ oder „{}“ erwartet, {} gefunden",
                    until[0],
                    self.describe()
                ));
            }
        }
        Ok(out)
    }

    fn stmt(&mut self) -> PResult<Node> {
        self.enter()?;
        let r = self.stmt_inner();
        self.leave();
        r
    }

    fn stmt_inner(&mut self) -> PResult<Node> {
        if self.is_word("begin") {
            return self.compound();
        }
        if self.is_word("if") {
            self.k += 1;
            let c = self.expr()?;
            self.word("then")?;
            let t = with("thenstmt", vec![self.stmt()?]);
            let mut ch = vec![c, t];
            if self.is_word("else") {
                self.k += 1;
                ch.push(with("elsestmt", vec![self.stmt()?]));
            }
            return Ok(with("ifstmt", ch));
        }
        if self.is_word("case") {
            self.k += 1;
            let mut ch = vec![self.expr()?];
            self.word("of")?;
            let mut any = false;
            loop {
                while self.is_sym(";") {
                    self.k += 1;
                }
                if self.is_word("end") {
                    break;
                }
                if self.is_word("else") {
                    self.k += 1;
                    let body = self.stmt_list(&["end"])?;
                    ch.push(with("elsestmt", vec![with("compoundstmt", body)]));
                    break;
                }
                let mut set = Vec::new();
                loop {
                    set.push(self.expr()?);
                    if self.is_sym(",") {
                        self.k += 1;
                    } else {
                        break;
                    }
                }
                self.sym(":")?;
                let body = self.stmt()?;
                ch.push(with("caseselector", vec![with("set", set), body]));
                any = true;
                if !self.is_sym(";") && !self.is_word("end") && !self.is_word("else") {
                    return self.fail(format!(
                        "„;“ oder „end“ erwartet, {} gefunden",
                        self.describe()
                    ));
                }
            }
            if !any {
                return self.fail("„case“ ohne Zweige");
            }
            self.word("end")?;
            return Ok(with("casestmt", ch));
        }
        if self.is_word("for") {
            self.k += 1;
            let (v, end) = self.ident("Laufvariable")?;
            self.sym(":=")?;
            let from = self.expr()?;
            let down = self.is_word("downto");
            if !down && !self.is_word("to") {
                return self.fail(format!(
                    "„to“ oder „downto“ erwartet, {} gefunden",
                    self.describe()
                ));
            }
            self.k += 1;
            let to = self.expr()?;
            self.word("do")?;
            let body = self.stmt()?;
            let mut n = with("forstmt", vec![leaf("ident", &v, end), from, to, body]);
            if down {
                n = n.attr("text", "downto");
            }
            return Ok(n);
        }
        if self.is_word("while") {
            self.k += 1;
            let c = self.expr()?;
            self.word("do")?;
            let b = self.stmt()?;
            return Ok(with("whilestmt", vec![c, b]));
        }
        if self.is_word("repeat") {
            self.k += 1;
            let mut body = self.stmt_list(&["until"])?;
            self.word("until")?;
            body.push(self.expr()?);
            return Ok(with("repeatstmt", body));
        }
        if self.is_word("with") {
            self.k += 1;
            let d = self.designator()?;
            self.word("do")?;
            let b = self.stmt()?;
            return Ok(with("with", vec![d, b]));
        }
        if self.is_word("exit") {
            self.k += 1;
            return Ok(Node::new("exit"));
        }
        if self.is_word("try") {
            self.k += 1;
            let mut body = self.stmt_list(&["finally", "except"])?;
            if self.is_word("except") {
                return self
                    .fail("„try … except“ ist im Syntaxbaum nicht vorgesehen (nur „finally“)");
            }
            self.word("finally")?;
            let fin = self.stmt_list(&["end"])?;
            self.word("end")?;
            body.push(with("finallystmt", fin));
            return Ok(with("trystmt", body));
        }
        if matches!(&self.cur().tok, Tok::Ident(s) if is_keyword(s)) {
            return self.fail(format!("Anweisung erwartet, {} gefunden", self.describe()));
        }
        if !matches!(self.cur().tok, Tok::Ident(_)) {
            return self.fail(format!("Anweisung erwartet, {} gefunden", self.describe()));
        }
        let d = self.designator()?;
        if self.is_sym(":=") {
            self.k += 1;
            let e = self.expr()?;
            return Ok(with("assignstmt", vec![d, e]));
        }
        if self.is_sym("=") {
            return self.fail("„:=“ erwartet (Zuweisung), „=“ gefunden");
        }
        Ok(with("callstmt", vec![d]))
    }

    fn designator(&mut self) -> PResult<Node> {
        self.enter()?;
        let mut parts = Vec::new();
        loop {
            let (n, end) = self.ident("Bezeichner")?;
            parts.push(leaf("node", &n, end));
            loop {
                let close = if self.is_sym("(") {
                    ")"
                } else if self.is_sym("[") {
                    "]"
                } else {
                    break;
                };
                self.k += 1;
                if !self.is_sym(close) {
                    loop {
                        parts.push(self.expr()?);
                        if self.is_sym(",") {
                            self.k += 1;
                        } else {
                            break;
                        }
                    }
                }
                self.sym(close)?;
            }
            if self.is_sym(".") {
                self.k += 1;
            } else {
                break;
            }
        }
        self.leave();
        Ok(with("dsgn", parts))
    }

    // Ausdruck: flache Tokenfolge in Quellreihenfolge; geprüft nach Pascal-Vorrang (§2).

    fn expr(&mut self) -> PResult<Node> {
        self.enter()?;
        let start = self.cur().at;
        let mut toks = Vec::new();
        self.relation(&mut toks)?;
        let end = self.toks[self.k.saturating_sub(1)].end;
        self.leave();
        Ok(with("expr", toks)
            .attr("pos", format!("{}:{}", start.0, start.1))
            .attr("pos1", format!("{}:{}", end.0, end.1)))
    }

    fn op_here(&mut self, text: &str, out: &mut Vec<Node>) {
        let end = self.cur().end;
        out.push(leaf("op", text, end));
        self.k += 1;
    }

    fn relation(&mut self, out: &mut Vec<Node>) -> PResult<()> {
        self.sum(out)?;
        loop {
            let op = match &self.cur().tok {
                Tok::Sym(s @ ("=" | "<>" | "<" | ">" | "<=" | ">=")) => (*s).to_owned(),
                Tok::Ident(w) if ["in", "is"].iter().any(|x| w.eq_ignore_ascii_case(x)) => {
                    w.to_ascii_lowercase()
                }
                _ => return Ok(()),
            };
            self.op_here(&op, out);
            self.sum(out)?;
        }
    }

    fn sum(&mut self, out: &mut Vec<Node>) -> PResult<()> {
        self.product(out)?;
        loop {
            let op = match &self.cur().tok {
                Tok::Sym(s @ ("+" | "-")) => (*s).to_owned(),
                Tok::Ident(w) if ["or", "xor"].iter().any(|x| w.eq_ignore_ascii_case(x)) => {
                    w.to_ascii_lowercase()
                }
                _ => return Ok(()),
            };
            self.op_here(&op, out);
            self.product(out)?;
        }
    }

    fn product(&mut self, out: &mut Vec<Node>) -> PResult<()> {
        self.unary(out)?;
        loop {
            let op = match &self.cur().tok {
                Tok::Sym(s @ ("*" | "/")) => (*s).to_owned(),
                Tok::Ident(w)
                    if ["div", "mod", "and", "shl", "shr"]
                        .iter()
                        .any(|x| w.eq_ignore_ascii_case(x)) =>
                {
                    w.to_ascii_lowercase()
                }
                _ => return Ok(()),
            };
            self.op_here(&op, out);
            self.unary(out)?;
        }
    }

    fn unary(&mut self, out: &mut Vec<Node>) -> PResult<()> {
        self.enter()?;
        if self.is_word("not") {
            self.op_here("not", out);
            self.unary(out)?;
        } else if self.is_sym("-") {
            // einstelliges Minus (beobachteter Operatortext `unminus`)
            self.op_here("unminus", out);
            self.unary(out)?;
        } else if self.is_sym("+") {
            self.op_here("+", out);
            self.unary(out)?;
        } else {
            self.primary(out)?;
        }
        self.leave();
        Ok(())
    }

    fn primary(&mut self, out: &mut Vec<Node>) -> PResult<()> {
        let end = self.cur().end;
        match self.cur().tok.clone() {
            Tok::Num(n) => {
                if super::expr::parse_number(&n).is_none() {
                    return self.fail(format!("ungültige Zahl „{n}“"));
                }
                out.push(leaf("number", &n, end));
                self.k += 1;
            }
            Tok::Str(s) => {
                if super::expr::parse_string_literal(&s).is_none() {
                    return self.fail(format!("ungültige Zeichenkette {s}"));
                }
                out.push(leaf("string", &s, end));
                self.k += 1;
            }
            Tok::Ident(w) if !is_keyword(&w) => out.push(self.designator()?),
            Tok::Sym("(") => {
                self.op_here("(", out);
                self.relation(out)?;
                if !self.is_sym(")") {
                    return self.fail(format!("„)“ erwartet, {} gefunden", self.describe()));
                }
                self.op_here(")", out);
            }
            Tok::Sym("[") => {
                return self.fail(
                    "Feld-Literale „[…]“ sind im Syntaxbaum nicht vorgesehen (Argumente einzeln angeben)",
                )
            }
            _ => return self.fail(format!("Operand erwartet, {} gefunden", self.describe())),
        }
        Ok(())
    }
}

/// Übersetzt Quelltext in den Knotenbaum (Wurzel `program`, §2) mit Positionen.
pub fn compile(src: &str) -> Result<Node, SourceError> {
    let toks = lex(src)?;
    let mut p = Parser {
        toks,
        k: 0,
        depth: 0,
    };
    let root = p.program()?;
    // Gegenprobe mit dem Leser (Ausdrucksauflösung, Kinderformen)
    if let Err(e) = super::Program::from_node(&root) {
        return Err(SourceError {
            line: 1,
            column: 1,
            message: e.to_string(),
        });
    }
    Ok(root)
}

/// Übersetzt Quelltext in eine FSXMLBIN-Datei.
pub fn compile_fsxml(src: &str) -> Result<Vec<u8>, SourceError> {
    let root = compile(src)?;
    super::write_fsxml(&root).map_err(|e| SourceError {
        line: 1,
        column: 1,
        message: e.to_string(),
    })
}

/// Baum ohne Positionen (`pos`, `pos1`) für Strukturvergleiche.
pub fn strip_positions(n: &Node) -> Node {
    Node {
        name: n.name.clone(),
        attributes: n
            .attributes
            .iter()
            .filter(|(k, _)| k != "pos" && k != "pos1")
            .cloned()
            .collect(),
        children: n.children.iter().map(strip_positions).collect(),
    }
}

// ---------- Rückwandlung ----------

const INDENT: &str = "  ";

struct Printer {
    out: String,
}

fn unknown(n: &Node) -> String {
    format!("unbekannter Knotentyp „{}“", n.name)
}

fn text_of(n: &Node) -> &str {
    n.text().unwrap_or("")
}

impl Printer {
    fn line(&mut self, depth: usize, s: &str) {
        for _ in 0..depth {
            self.out.push_str(INDENT);
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn program(&mut self, root: &Node) -> Result<(), String> {
        if root.name != "program" {
            return Err(format!(
                "Wurzel „program“ erwartet, „{}“ gefunden",
                root.name
            ));
        }
        let mut first = true;
        let mut in_const = false;
        for c in &root.children {
            match c.name.as_str() {
                "const" => {
                    if !in_const {
                        if !first {
                            self.out.push('\n');
                        }
                        self.line(0, "const");
                        in_const = true;
                    }
                    let [id, e] = c.children.as_slice() else {
                        return Err("„const“ braucht Name und Ausdruck".into());
                    };
                    self.line(1, &format!("{} = {};", text_of(id), expr(e)?));
                    first = false;
                }
                "procedure" | "function" => {
                    if !first {
                        self.out.push('\n');
                    }
                    in_const = false;
                    self.routine(c, 0)?;
                    first = false;
                }
                "compoundstmt" => {
                    if !c.children.is_empty() {
                        if !first {
                            self.out.push('\n');
                        }
                        self.line(0, "begin");
                        self.stmts(&c.children, 1)?;
                        self.line(0, "end.");
                    }
                    in_const = false;
                }
                "types" => {}
                _ => return Err(unknown(c)),
            }
        }
        Ok(())
    }

    fn routine(&mut self, n: &Node, depth: usize) -> Result<(), String> {
        let is_fn = n.name == "function";
        let mut head = format!("{} ", n.name);
        let mut rest = n.children.iter().peekable();
        match rest.next() {
            Some(nm) if nm.name == "name" => head.push_str(text_of(nm)),
            _ => return Err(format!("„{}“ ohne Namen", n.name)),
        }
        if rest.peek().is_some_and(|c| c.name == "parameters") {
            let p = rest.next().expect("geprüft");
            let mut groups = Vec::new();
            let mut by_ref = false;
            for g in &p.children {
                match g.name.as_str() {
                    "varparams" => by_ref = true,
                    "var" => {
                        groups.push(format!(
                            "{}{}",
                            if by_ref { "var " } else { "" },
                            var_group(g)?
                        ));
                        by_ref = false;
                    }
                    _ => return Err(unknown(g)),
                }
            }
            head.push_str(&format!("({})", groups.join("; ")));
        }
        if is_fn {
            match rest.next() {
                Some(t) if t.name == "type" => head.push_str(&format!(": {}", text_of(t))),
                _ => return Err("Funktion ohne Ergebnistyp".into()),
            }
        }
        head.push(';');
        self.line(depth, &head);
        let mut in_var = false;
        let mut body = None;
        for c in rest {
            match c.name.as_str() {
                "var" => {
                    if !in_var {
                        self.line(depth, "var");
                        in_var = true;
                    }
                    self.line(depth + 1, &format!("{};", var_group(c)?));
                }
                "procedure" | "function" => {
                    in_var = false;
                    self.routine(c, depth + 1)?;
                }
                "compoundstmt" => body = Some(c),
                _ => return Err(unknown(c)),
            }
        }
        let body = body.ok_or_else(|| format!("„{}“ ohne Rumpf", n.name))?;
        self.line(depth, "begin");
        self.stmts(&body.children, depth + 1)?;
        self.line(depth, "end;");
        Ok(())
    }

    fn stmts(&mut self, list: &[Node], depth: usize) -> Result<(), String> {
        for s in list {
            let start = self.out.len();
            self.stmt(s, depth)?;
            // „;“ an das Ende der letzten Zeile der Anweisung
            if self.out.ends_with('\n') && self.out.len() > start {
                self.out.pop();
                self.out.push_str(";\n");
            }
        }
        Ok(())
    }

    /// Anweisung als Zweig (`then`, `do`, `else`): `begin … end` bleibt auf der Kopfzeile.
    fn branch(&mut self, head: String, s: &Node, depth: usize) -> Result<(), String> {
        if s.name == "compoundstmt" {
            self.line(depth, &format!("{head} begin"));
            self.stmts(&s.children, depth + 1)?;
            self.line(depth, "end");
        } else {
            self.line(depth, &head);
            self.stmt(s, depth + 1)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Node, depth: usize) -> Result<(), String> {
        let ch = &s.children;
        match s.name.as_str() {
            "compoundstmt" => {
                self.line(depth, "begin");
                self.stmts(ch, depth + 1)?;
                self.line(depth, "end");
            }
            "assignstmt" => {
                let [d, e] = ch.as_slice() else {
                    return Err("„assignstmt“ braucht Ziel und Wert".into());
                };
                self.line(depth, &format!("{} := {}", dsgn(d)?, expr(e)?));
            }
            "callstmt" => {
                let [d] = ch.as_slice() else {
                    return Err("„callstmt“ braucht einen Designator".into());
                };
                self.line(depth, &dsgn(d)?);
            }
            "ifstmt" => {
                let (c, t, e) = match ch.as_slice() {
                    [c, t] => (c, t, None),
                    [c, t, e] => (c, t, Some(e)),
                    _ => return Err("„ifstmt“ braucht 2 oder 3 Kinder".into()),
                };
                let t = single(t, "thenstmt")?;
                self.branch(format!("if {} then", expr(c)?), t, depth)?;
                if let Some(e) = e {
                    let e = single(e, "elsestmt")?;
                    self.branch("else".into(), e, depth)?;
                }
            }
            "casestmt" => {
                let (sel, rest) = ch.split_first().ok_or("„casestmt“ ohne Ausdruck")?;
                self.line(depth, &format!("case {} of", expr(sel)?));
                for b in rest {
                    match b.name.as_str() {
                        "caseselector" => {
                            let [set, body] = b.children.as_slice() else {
                                return Err("„caseselector“ braucht Werte und Anweisung".into());
                            };
                            let vals: Vec<String> =
                                set.children.iter().map(expr).collect::<Result<_, _>>()?;
                            let start = self.out.len();
                            self.branch(format!("{}:", vals.join(", ")), body, depth + 1)?;
                            if self.out.len() > start {
                                self.out.pop();
                                self.out.push_str(";\n");
                            }
                        }
                        "elsestmt" => {
                            self.line(depth, "else");
                            match b.children.as_slice() {
                                [c] if c.name == "compoundstmt" => {
                                    self.stmts(&c.children, depth + 1)?
                                }
                                list => self.stmts(list, depth + 1)?,
                            }
                        }
                        _ => return Err(unknown(b)),
                    }
                }
                self.line(depth, "end");
            }
            "forstmt" => {
                let [v, a, b, body] = ch.as_slice() else {
                    return Err("„forstmt“ braucht 4 Kinder".into());
                };
                let dir = if s.text().is_some_and(|t| t.eq_ignore_ascii_case("downto")) {
                    "downto"
                } else {
                    "to"
                };
                let head = format!("for {} := {} {dir} {} do", text_of(v), expr(a)?, expr(b)?);
                self.branch(head, body, depth)?;
            }
            "whilestmt" => {
                let [c, body] = ch.as_slice() else {
                    return Err("„whilestmt“ braucht 2 Kinder".into());
                };
                self.branch(format!("while {} do", expr(c)?), body, depth)?;
            }
            "repeatstmt" => {
                let (cond, body) = ch.split_last().ok_or("„repeatstmt“ ohne Bedingung")?;
                self.line(depth, "repeat");
                self.stmts(body, depth + 1)?;
                self.line(depth, &format!("until {}", expr(cond)?));
            }
            "with" => {
                let [d, body] = ch.as_slice() else {
                    return Err("„with“ braucht 2 Kinder".into());
                };
                self.branch(format!("with {} do", dsgn(d)?), body, depth)?;
            }
            "exit" => self.line(depth, "exit"),
            "trystmt" => {
                let (fin, body) = ch.split_last().ok_or("„trystmt“ ohne „finallystmt“")?;
                if fin.name != "finallystmt" {
                    return Err("letztes Kind von „trystmt“ muss „finallystmt“ sein".into());
                }
                self.line(depth, "try");
                self.stmts(body, depth + 1)?;
                self.line(depth, "finally");
                self.stmts(&fin.children, depth + 1)?;
                self.line(depth, "end");
            }
            _ => return Err(unknown(s)),
        }
        Ok(())
    }
}

fn single<'a>(n: &'a Node, name: &str) -> Result<&'a Node, String> {
    if n.name != name {
        return Err(format!("„{name}“ erwartet, „{}“ gefunden", n.name));
    }
    match n.children.as_slice() {
        [s] => Ok(s),
        _ => Err(format!("„{name}“ braucht genau eine Anweisung")),
    }
}

fn var_group(g: &Node) -> Result<String, String> {
    let (t, names) = g.children.split_last().ok_or("leere Variablengruppe")?;
    if t.name != "type" {
        return Err("Variablengruppe ohne Typ".into());
    }
    let names: Vec<&str> = names.iter().map(text_of).collect();
    Ok(format!("{}: {}", names.join(", "), text_of(t)))
}

/// Designator als Text: `A(x).B.C(y, z)`.
fn dsgn(d: &Node) -> Result<String, String> {
    if d.name != "dsgn" {
        return Err(format!("„dsgn“ erwartet, „{}“ gefunden", d.name));
    }
    let mut out = String::new();
    let mut args: Vec<String> = Vec::new();
    let flush = |out: &mut String, args: &mut Vec<String>| {
        if !args.is_empty() {
            out.push_str(&format!("({})", args.join(", ")));
            args.clear();
        }
    };
    for c in &d.children {
        match c.name.as_str() {
            "node" => {
                flush(&mut out, &mut args);
                if !out.is_empty() {
                    out.push('.');
                }
                out.push_str(text_of(c));
            }
            "expr" => args.push(expr(c)?),
            _ => return Err(unknown(c)),
        }
    }
    flush(&mut out, &mut args);
    Ok(out)
}

/// Ausdruck als Text aus der flachen Tokenfolge (Klammern wie im Baum).
fn expr(e: &Node) -> Result<String, String> {
    if e.name != "expr" {
        return Err(format!("„expr“ erwartet, „{}“ gefunden", e.name));
    }
    let mut out = String::new();
    let mut expect_operand = true;
    let mut glue = true; // kein Leerzeichen vor dem nächsten Token
    for t in &e.children {
        let (s, operand, unary, open, close) = match t.name.as_str() {
            "number" | "string" => (text_of(t).to_owned(), true, false, false, false),
            "dsgn" => (dsgn(t)?, true, false, false, false),
            "expr" => (format!("({})", expr(t)?), true, false, false, false),
            "op" => {
                let x = text_of(t);
                let lower = x.to_ascii_lowercase();
                match lower.as_str() {
                    "(" => ("(".into(), false, false, true, false),
                    ")" => (")".into(), false, false, false, true),
                    "unminus" => ("-".into(), false, true, false, false),
                    "-" | "+" if expect_operand => (lower.clone(), false, true, false, false),
                    "not" => ("not".into(), false, true, false, false),
                    _ => (lower, false, false, false, false),
                }
            }
            _ => return Err(unknown(t)),
        };
        if !glue && !close {
            out.push(' ');
        }
        out.push_str(&s);
        // nach „(“ und nach einstelligem Zeichen-Operator kein Leerzeichen; „not“ braucht eines
        glue = open || (unary && s != "not");
        expect_operand = !(operand || close);
    }
    Ok(out)
}

/// Wandelt den Knotenbaum in lesbaren Quelltext (einheitlich eingerückt, ohne Kommentare).
pub fn to_source(root: &Node) -> Result<String, String> {
    let mut p = Printer { out: String::new() };
    p.program(root)?;
    Ok(p.out)
}

#[cfg(test)]
mod tests;
