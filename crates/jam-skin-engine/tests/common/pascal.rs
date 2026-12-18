//! Kleiner Übersetzer Pascal-Quelltext → FSXMLBIN-Knotenbaum für Tests (eigener Schreiber nach
//! `skin-script.md` §1/§2). Deckt die Sprachmittel der Testskripte ab: Konstanten, Routinen
//! (auch verschachtelt, `var`-Parameter), Variablen, alle Anweisungen, flache Ausdrücke.
//! `while`/`repeat`/`downto`/`case … else` mit den Knotennamen der Übergangslösung
//! (Rückfrage 75).

#![allow(dead_code)]

use jam_skin_format::script::{write_fsxml, Node};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Num(String),
    Str(String),
    Sym(String),
}

fn lex(src: &str) -> Vec<(Tok, u32, u32)> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line, mut col) = (0usize, 1u32, 1u32);
    let adv = |i: &mut usize, line: &mut u32, col: &mut u32, chars: &[char]| {
        if chars[*i] == '\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
        *i += 1;
    };
    while i < chars.len() {
        let c = chars[i];
        let (l0, c0) = (line, col);
        if c.is_whitespace() {
            adv(&mut i, &mut line, &mut col, &chars);
        } else if c == '{' {
            while i < chars.len() && chars[i] != '}' {
                adv(&mut i, &mut line, &mut col, &chars);
            }
            adv(&mut i, &mut line, &mut col, &chars);
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                adv(&mut i, &mut line, &mut col, &chars);
            }
        } else if c.is_ascii_alphabetic() || c == '_' {
            let mut s = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                s.push(chars[i]);
                adv(&mut i, &mut line, &mut col, &chars);
            }
            out.push((Tok::Ident(s), l0, c0));
        } else if c.is_ascii_digit() || c == '$' {
            let mut s = String::new();
            s.push(c);
            adv(&mut i, &mut line, &mut col, &chars);
            while i < chars.len()
                && (chars[i].is_ascii_hexdigit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())))
            {
                s.push(chars[i]);
                adv(&mut i, &mut line, &mut col, &chars);
            }
            out.push((Tok::Num(s), l0, c0));
        } else if c == '\'' {
            let mut s = String::from("'");
            adv(&mut i, &mut line, &mut col, &chars);
            loop {
                let ch = chars[i];
                s.push(ch);
                adv(&mut i, &mut line, &mut col, &chars);
                if ch == '\'' {
                    if i < chars.len() && chars[i] == '\'' {
                        s.push('\'');
                        adv(&mut i, &mut line, &mut col, &chars);
                    } else {
                        break;
                    }
                }
            }
            out.push((Tok::Str(s), l0, c0));
        } else {
            let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            let sym = if [":=", "<=", ">=", "<>"].contains(&two.as_str()) {
                two
            } else {
                c.to_string()
            };
            for _ in 0..sym.chars().count() {
                adv(&mut i, &mut line, &mut col, &chars);
            }
            out.push((Tok::Sym(sym), l0, c0));
        }
    }
    out
}

struct P {
    toks: Vec<(Tok, u32, u32)>,
    k: usize,
}

fn leaf(name: &str, text: &str, line: u32, col: u32) -> Node {
    Node::new(name)
        .attr("text", text)
        .attr("pos", format!("{line}:{col}"))
}

fn with_children(name: &str, children: Vec<Node>) -> Node {
    let mut n = Node::new(name);
    n.children = children;
    n
}

const WORD_OPS: &[&str] = &[
    "not", "and", "or", "xor", "div", "mod", "shl", "shr", "in", "is",
];
const STOP: &[&str] = &[
    "then", "do", "of", "to", "downto", "until", "end", "else", "finally",
];

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.k).map(|t| &t.0)
    }
    fn pos(&self) -> (u32, u32) {
        self.toks.get(self.k).map_or((0, 0), |t| (t.1, t.2))
    }
    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(s)) if s.eq_ignore_ascii_case(w))
    }
    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if x == s)
    }
    fn word(&mut self, w: &str) {
        assert!(
            self.is_word(w),
            "„{w}“ erwartet bei {:?}",
            self.toks.get(self.k)
        );
        self.k += 1;
    }
    fn sym(&mut self, s: &str) {
        assert!(
            self.is_sym(s),
            "„{s}“ erwartet bei {:?}",
            self.toks.get(self.k)
        );
        self.k += 1;
    }
    fn ident(&mut self) -> (String, u32, u32) {
        match self.toks.get(self.k).cloned() {
            Some((Tok::Ident(s), l, c)) => {
                self.k += 1;
                (s, l, c)
            }
            t => panic!("Bezeichner erwartet: {t:?}"),
        }
    }
    fn skip_semis(&mut self) {
        while self.is_sym(";") {
            self.k += 1;
        }
    }

    fn program(&mut self) -> Node {
        let mut children = Vec::new();
        let mut main = None;
        while self.peek().is_some() {
            if self.is_word("const") {
                self.k += 1;
                while matches!(self.peek(), Some(Tok::Ident(_)))
                    && !self.is_word("procedure")
                    && !self.is_word("function")
                    && !self.is_word("begin")
                {
                    let (n, l, c) = self.ident();
                    self.sym("=");
                    let e = self.expr();
                    self.sym(";");
                    children.push(with_children("const", vec![leaf("ident", &n, l, c), e]));
                }
            } else if self.is_word("procedure") || self.is_word("function") {
                children.push(self.routine());
            } else if self.is_word("begin") {
                main = Some(self.compound());
                if self.is_sym(".") {
                    self.k += 1;
                }
            } else {
                panic!("unerwartet: {:?}", self.toks.get(self.k));
            }
        }
        children.push(main.unwrap_or_else(|| Node::new("compoundstmt")));
        children.push(Node::new("types"));
        with_children("program", children)
    }

    fn var_group(&mut self) -> Node {
        let mut names = Vec::new();
        loop {
            let (n, l, c) = self.ident();
            names.push(leaf("ident", &n, l, c));
            if self.is_sym(",") {
                self.k += 1;
            } else {
                break;
            }
        }
        self.sym(":");
        let (t, l, c) = self.ident();
        names.push(leaf("type", &t, l, c));
        with_children("var", names)
    }

    fn routine(&mut self) -> Node {
        let is_fn = self.is_word("function");
        self.k += 1;
        let (name, l, c) = self.ident();
        let mut children = vec![leaf("name", &name, l, c)];
        if self.is_sym("(") {
            self.k += 1;
            let mut params = Vec::new();
            while !self.is_sym(")") {
                if self.is_word("var") {
                    self.k += 1;
                    params.push(Node::new("varparams"));
                } else if self.is_word("const") {
                    self.k += 1;
                }
                params.push(self.var_group());
                if self.is_sym(";") {
                    self.k += 1;
                }
            }
            self.sym(")");
            children.push(with_children("parameters", params));
        }
        if is_fn {
            self.sym(":");
            let (t, l, c) = self.ident();
            children.push(leaf("type", &t, l, c));
        }
        self.skip_semis();
        loop {
            if self.is_word("var") {
                self.k += 1;
                while matches!(self.peek(), Some(Tok::Ident(_)))
                    && !self.is_word("begin")
                    && !self.is_word("procedure")
                    && !self.is_word("function")
                    && !self.is_word("var")
                {
                    children.push(self.var_group());
                    self.skip_semis();
                }
            } else if self.is_word("procedure") || self.is_word("function") {
                children.push(self.routine());
            } else {
                break;
            }
        }
        children.push(self.compound());
        self.skip_semis();
        with_children(if is_fn { "function" } else { "procedure" }, children)
    }

    fn compound(&mut self) -> Node {
        self.word("begin");
        let stmts = self.stmts(&["end"]);
        self.word("end");
        with_children("compoundstmt", stmts)
    }

    fn stmts(&mut self, until: &[&str]) -> Vec<Node> {
        let mut out = Vec::new();
        loop {
            self.skip_semis();
            if until.iter().any(|w| self.is_word(w)) || self.peek().is_none() {
                break;
            }
            out.push(self.stmt());
        }
        out
    }

    fn stmt(&mut self) -> Node {
        if self.is_word("begin") {
            return self.compound();
        }
        if self.is_word("if") {
            self.k += 1;
            let c = self.expr();
            self.word("then");
            let t = with_children("thenstmt", vec![self.stmt()]);
            let mut ch = vec![c, t];
            if self.is_word("else") {
                self.k += 1;
                ch.push(with_children("elsestmt", vec![self.stmt()]));
            }
            return with_children("ifstmt", ch);
        }
        if self.is_word("case") {
            self.k += 1;
            let mut ch = vec![self.expr()];
            self.word("of");
            loop {
                self.skip_semis();
                if self.is_word("end") {
                    break;
                }
                if self.is_word("else") {
                    self.k += 1;
                    let body = self.stmts(&["end"]);
                    ch.push(with_children(
                        "elsestmt",
                        vec![with_children("compoundstmt", body)],
                    ));
                    break;
                }
                let mut set = Vec::new();
                loop {
                    set.push(self.expr());
                    if self.is_sym(",") {
                        self.k += 1;
                    } else {
                        break;
                    }
                }
                self.sym(":");
                let body = self.stmt();
                ch.push(with_children(
                    "caseselector",
                    vec![with_children("set", set), body],
                ));
            }
            self.word("end");
            return with_children("casestmt", ch);
        }
        if self.is_word("for") {
            self.k += 1;
            let (v, l, c) = self.ident();
            self.sym(":=");
            let from = self.expr();
            let down = self.is_word("downto");
            self.k += 1;
            let to = self.expr();
            self.word("do");
            let body = self.stmt();
            let mut n = with_children("forstmt", vec![leaf("ident", &v, l, c), from, to, body]);
            if down {
                n = n.attr("text", "downto");
            }
            return n;
        }
        if self.is_word("while") {
            self.k += 1;
            let c = self.expr();
            self.word("do");
            let b = self.stmt();
            return with_children("whilestmt", vec![c, b]);
        }
        if self.is_word("repeat") {
            self.k += 1;
            let mut body = self.stmts(&["until"]);
            self.word("until");
            body.push(self.expr());
            return with_children("repeatstmt", body);
        }
        if self.is_word("with") {
            self.k += 1;
            let d = self.designator();
            self.word("do");
            let b = self.stmt();
            return with_children("with", vec![d, b]);
        }
        if self.is_word("exit") {
            self.k += 1;
            return Node::new("exit");
        }
        if self.is_word("try") {
            self.k += 1;
            let mut body = self.stmts(&["finally"]);
            self.word("finally");
            let fin = self.stmts(&["end"]);
            self.word("end");
            body.push(with_children("finallystmt", fin));
            return with_children("trystmt", body);
        }
        let d = self.designator();
        if self.is_sym(":=") {
            self.k += 1;
            let e = self.expr();
            return with_children("assignstmt", vec![d, e]);
        }
        with_children("callstmt", vec![d])
    }

    fn designator(&mut self) -> Node {
        let mut parts = Vec::new();
        loop {
            let (n, l, c) = self.ident();
            parts.push(leaf("node", &n, l, c));
            for (open, close) in [("(", ")"), ("[", "]")] {
                if self.is_sym(open) {
                    self.k += 1;
                    while !self.is_sym(close) {
                        parts.push(self.expr());
                        if self.is_sym(",") {
                            self.k += 1;
                        }
                    }
                    self.k += 1;
                }
            }
            if self.is_sym(".") {
                self.k += 1;
            } else {
                break;
            }
        }
        with_children("dsgn", parts)
    }

    fn expr(&mut self) -> Node {
        let (l, c) = self.pos();
        let mut toks = Vec::new();
        let mut depth = 0i32;
        while let Some(t) = self.peek().cloned() {
            let (tl, tc) = self.pos();
            match t {
                Tok::Ident(w) if STOP.iter().any(|s| w.eq_ignore_ascii_case(s)) => break,
                Tok::Ident(w) if WORD_OPS.iter().any(|s| w.eq_ignore_ascii_case(s)) => {
                    toks.push(leaf("op", &w.to_ascii_lowercase(), tl, tc));
                    self.k += 1;
                }
                Tok::Ident(_) => toks.push(self.designator()),
                Tok::Num(n) => {
                    toks.push(leaf("number", &n, tl, tc));
                    self.k += 1;
                }
                Tok::Str(s) => {
                    toks.push(leaf("string", &s, tl, tc));
                    self.k += 1;
                }
                Tok::Sym(s) => match s.as_str() {
                    "(" => {
                        depth += 1;
                        toks.push(leaf("op", "(", tl, tc));
                        self.k += 1;
                    }
                    ")" if depth > 0 => {
                        depth -= 1;
                        toks.push(leaf("op", ")", tl, tc));
                        self.k += 1;
                    }
                    "+" | "-" | "*" | "/" | "=" | "<" | ">" | "<=" | ">=" | "<>" => {
                        toks.push(leaf("op", &s, tl, tc));
                        self.k += 1;
                    }
                    _ => break,
                },
            }
        }
        with_children("expr", toks)
            .attr("pos", format!("{l}:{c}"))
            .attr("pos1", format!("{l}:{c}"))
    }
}

/// Übersetzt Quelltext in den Knotenbaum (Wurzel `program`).
pub fn compile(src: &str) -> Node {
    let mut p = P {
        toks: lex(src),
        k: 0,
    };
    p.program()
}

/// Übersetzt Quelltext in eine FSXMLBIN-Datei (eigener Schreiber).
pub fn fsxml(src: &str) -> Vec<u8> {
    write_fsxml(&compile(src)).expect("FSXMLBIN schreiben")
}
