//! Testfälle aus docs/spec/skin-script.md (Format und Syntaxbaum; Laufzeitsemantik gehört in
//! jam-skin-engine – hier wird nur die Struktur geprüft, Ausdrücke mit einem Test-Auswerter).

mod common;
use common::fuzz;

use jam_skin_format::script::{
    format_attribute_line, parse_attribute_line, read_fsxml, read_program, write_fsxml, BinaryOp,
    Expr, Node, NumberValue, Pos, Program, RoutineKind, Statement, UnaryOp,
};

fn t(name: &str, text: &str) -> Node {
    Node::new(name).attr("text", text).attr("pos", "1:1")
}
fn num(v: &str) -> Node {
    t("number", v)
}
fn op(v: &str) -> Node {
    t("op", v)
}
fn s(v: &str) -> Node {
    t("string", v)
}
fn dsgn(parts: Vec<Node>) -> Node {
    let mut d = Node::new("dsgn");
    d.children = parts;
    d
}
fn id(v: &str) -> Node {
    dsgn(vec![t("node", v)])
}
fn expr(toks: Vec<Node>) -> Node {
    let mut e = Node::new("expr").attr("pos", "2:5").attr("pos1", "2:9");
    e.children = toks;
    e
}
fn compound(stmts: Vec<Node>) -> Node {
    let mut c = Node::new("compoundstmt");
    c.children = stmts;
    c
}
fn program(children: Vec<Node>) -> Node {
    let mut p = Node::new("program");
    p.children = children;
    p
}

// ------------------------------------------------------------ Test-Auswerter (nur Ausdrücke)

#[derive(Debug, PartialEq)]
enum V {
    I(i64),
    F(f64),
    B(bool),
    S(String),
}

fn eval(e: &Expr) -> V {
    match e {
        Expr::Number { value, .. } => match value {
            NumberValue::Int(i) => V::I(*i),
            NumberValue::Float(f) => V::F(*f),
        },
        Expr::Str { value, .. } => V::S(value.clone()),
        Expr::Designator(d) => match d.path().to_ascii_lowercase().as_str() {
            "true" => V::B(true),
            "false" => V::B(false),
            p => panic!("unbekannt {p}"),
        },
        Expr::Unary { op, operand, .. } => match (op, eval(operand)) {
            (UnaryOp::Neg, V::I(i)) => V::I(-i),
            (UnaryOp::Not, V::B(b)) => V::B(!b),
            x => panic!("{x:?}"),
        },
        Expr::Binary { op, lhs, rhs, .. } => {
            let (a, b) = (eval(lhs), eval(rhs));
            match (op, a, b) {
                (BinaryOp::Add, V::I(a), V::I(b)) => V::I(a + b),
                (BinaryOp::Sub, V::I(a), V::I(b)) => V::I(a - b),
                (BinaryOp::Mul, V::I(a), V::I(b)) => V::I(a * b),
                (BinaryOp::IntDiv, V::I(a), V::I(b)) => V::I(a / b),
                (BinaryOp::Div, V::I(a), V::I(b)) => V::F(a as f64 / b as f64),
                (BinaryOp::Eq, V::I(a), V::I(b)) => V::B(a == b),
                (BinaryOp::Lt, V::I(a), V::I(b)) => V::B(a < b),
                (BinaryOp::Eq, V::B(a), V::B(b)) => V::B(a == b),
                (BinaryOp::And, V::B(a), V::B(b)) => V::B(a && b),
                (BinaryOp::Or, V::B(a), V::B(b)) => V::B(a || b),
                x => panic!("{x:?}"),
            }
        }
    }
}

fn eval_tokens(toks: Vec<Node>) -> V {
    // über eine Konstante im Programm, damit der öffentliche Weg genutzt wird
    let p = program(vec![
        Node::new("const").child(t("ident", "C")).child(expr(toks)),
        compound(vec![]),
        Node::new("types"),
    ]);
    let bytes = write_fsxml(&p).unwrap();
    let prog = read_program(&bytes).unwrap();
    eval(&prog.consts[0].value)
}

// ------------------------------------------------------------ Tests

#[test]
fn minimal_tree_byte_identical() {
    let p = program(vec![compound(vec![]), Node::new("types")]);
    let b = write_fsxml(&p).unwrap();
    let mut exp = b"FSXMLBIN".to_vec();
    let put = |out: &mut Vec<u8>, name: &str, kids: u32| {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        for c in name.encode_utf16() {
            out.extend_from_slice(&c.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&kids.to_le_bytes());
    };
    put(&mut exp, "program", 2);
    put(&mut exp, "compoundstmt", 0);
    put(&mut exp, "types", 0);
    assert_eq!(b, exp);
    let n = read_fsxml(&b).unwrap();
    assert_eq!(n, p);
    assert_eq!(write_fsxml(&n).unwrap(), b);
    let prog = Program::from_node(&n).unwrap();
    assert!(prog.routines.is_empty() && prog.main.is_empty());
}

#[test]
fn expressions() {
    assert_eq!(
        eval_tokens(vec![num("1"), op("+"), num("2"), op("*"), num("3")]),
        V::I(7)
    );
    assert_eq!(
        eval_tokens(vec![
            op("("),
            num("1"),
            op("+"),
            num("2"),
            op(")"),
            op("*"),
            num("3")
        ]),
        V::I(9)
    );
    assert_eq!(
        eval_tokens(vec![op("unminus"), num("2"), op("*"), num("3")]),
        V::I(-6)
    );
    assert_eq!(eval_tokens(vec![num("7"), op("div"), num("2")]), V::I(3));
    assert_eq!(eval_tokens(vec![num("7"), op("/"), num("2")]), V::F(3.5));
    assert_eq!(
        eval_tokens(vec![
            op("not"),
            op("("),
            num("1"),
            op("="),
            num("2"),
            op(")")
        ]),
        V::B(true)
    );
    assert_eq!(eval_tokens(vec![num("$FF")]), V::I(255));
    assert_eq!(eval_tokens(vec![num("$FF99DDFF")]), V::I(0xFF99_DDFF));
    assert_eq!(eval_tokens(vec![num("0.5")]), V::F(0.5));
    assert_eq!(eval_tokens(vec![s("'It''s'")]), V::S("It's".into()));
    assert_eq!(eval_tokens(vec![s("'a'#65'b'")]), V::S("aAb".into()));
    // Linksassoziativität und Vorrang
    assert_eq!(
        eval_tokens(vec![num("10"), op("-"), num("3"), op("-"), num("2")]),
        V::I(5)
    );
    assert_eq!(
        eval_tokens(vec![num("1"), op("<"), num("2"), op("="), id("True")]),
        V::B(true)
    );
    assert_eq!(
        eval_tokens(vec![
            id("true"),
            op("or"),
            id("False"),
            op("and"),
            id("False")
        ]),
        V::B(true),
        "and bindet stärker als or"
    );
    assert_eq!(
        eval_tokens(vec![op("-"), num("4"), op("+"), num("1")]),
        V::I(-3)
    );
}

#[test]
fn expression_tree_shape() {
    let p = program(vec![Node::new("const")
        .child(t("ident", "C"))
        .child(expr(vec![num("1"), op("+"), num("2"), op("*"), num("3")]))]);
    let prog = Program::from_node(&p).unwrap();
    match &prog.consts[0].value {
        Expr::Binary {
            op: BinaryOp::Add,
            rhs,
            pos,
            ..
        } => {
            assert!(matches!(
                **rhs,
                Expr::Binary {
                    op: BinaryOp::Mul,
                    ..
                }
            ));
            assert_eq!(*pos, Some(Pos { line: 1, column: 1 }));
        }
        e => panic!("{e:?}"),
    }
}

/// Ein Programm mit allen Anweisungsarten.
fn full_program() -> Node {
    let params = Node::new("parameters")
        .child(Node::new("varparams"))
        .child(
            Node::new("var")
                .child(t("ident", "State"))
                .child(t("type", "Integer")),
        )
        .child(
            Node::new("var")
                .child(t("ident", "A"))
                .child(t("ident", "B"))
                .child(t("type", "TComponent")),
        );
    let inner_fn = Node::new("function")
        .child(t("name", "Twice"))
        .child(
            Node::new("parameters").child(
                Node::new("var")
                    .child(t("ident", "X"))
                    .child(t("type", "integer")),
            ),
        )
        .child(t("type", "Integer"))
        .child(compound(vec![Node::new("assignstmt")
            .child(id("Result"))
            .child(expr(vec![id("X"), op("*"), num("2")]))]));
    let if_stmt = Node::new("ifstmt")
        .child(expr(vec![id("State"), op("="), num("0")]))
        .child(Node::new("thenstmt").child(Node::new("exit")))
        .child(Node::new("elsestmt").child(compound(vec![])));
    let case_stmt = {
        let mut c = Node::new("casestmt").child(expr(vec![id("State")]));
        for i in 1..=3 {
            c = c.child(
                Node::new("caseselector")
                    .child(Node::new("set").child(expr(vec![num(&i.to_string())])))
                    .child(
                        Node::new("assignstmt")
                            .child(id("Sum"))
                            .child(expr(vec![num("0")])),
                    ),
            );
        }
        c
    };
    let for_stmt = Node::new("forstmt")
        .child(t("ident", "I"))
        .child(expr(vec![num("1")]))
        .child(expr(vec![num("5")]))
        .child(Node::new("assignstmt").child(id("Sum")).child(expr(vec![
            id("Sum"),
            op("+"),
            id("I"),
        ])));
    let with_stmt = Node::new("with")
        .child(id("A"))
        .child(Node::new("callstmt").child(dsgn(vec![
            t("node", "FindObject"),
            expr(vec![s("'x'")]),
            t("node", "Get"),
            expr(vec![s("'Position'")]),
            expr(vec![num("1")]),
        ])));
    let assign_var = Node::new("assignstmt")
        .child(id("State"))
        .child(expr(vec![dsgn(vec![
            t("node", "Twice"),
            expr(vec![id("Sum")]),
        ])]));
    let execute = Node::new("procedure")
        .child(t("name", "Execute"))
        .child(params)
        .child(
            Node::new("var")
                .child(t("ident", "I"))
                .child(t("ident", "Sum"))
                .child(t("type", "Integer")),
        )
        .child(inner_fn)
        .child(compound(vec![
            if_stmt, case_stmt, for_stmt, with_stmt, assign_var,
        ]));
    program(vec![
        Node::new("const")
            .child(t("ident", "K"))
            .child(expr(vec![num("3")])),
        execute,
        compound(vec![]),
        Node::new("types"),
    ])
}

#[test]
fn statements() {
    let bytes = write_fsxml(&full_program()).unwrap();
    assert_eq!(write_fsxml(&read_fsxml(&bytes).unwrap()).unwrap(), bytes);
    let p = read_program(&bytes).unwrap();
    let ex = p.entry_point().unwrap();
    assert_eq!(p.routine("EXECUTE").unwrap().name.name, "Execute");
    assert_eq!(ex.kind, RoutineKind::Procedure);
    assert_eq!(ex.params.len(), 2);
    assert!(ex.params[0].by_ref);
    assert!(!ex.params[1].by_ref);
    assert_eq!(ex.params[1].group.names.len(), 2);
    assert_eq!(ex.locals[0].names.len(), 2);
    let f = &ex.nested[0];
    assert_eq!(f.kind, RoutineKind::Function);
    assert_eq!(f.result_type.as_deref(), Some("Integer"));
    assert!(matches!(&f.body[0], Statement::Assign { target, .. } if target.path() == "Result"));
    match &ex.body[0] {
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => {
            assert_eq!(**then_branch, Statement::Exit);
            assert!(else_branch.is_some());
        }
        s => panic!("{s:?}"),
    }
    match &ex.body[1] {
        Statement::Case { branches, .. } => assert_eq!(branches.len(), 3),
        s => panic!("{s:?}"),
    }
    match &ex.body[2] {
        Statement::For { var, from, to, .. } => {
            assert_eq!(var.name, "I");
            assert_eq!(eval(from), V::I(1));
            assert_eq!(eval(to), V::I(5));
        }
        s => panic!("{s:?}"),
    }
    match &ex.body[3] {
        Statement::With { object, body } => {
            assert_eq!(object.path(), "A");
            let Statement::Call(d) = &**body else {
                panic!()
            };
            assert_eq!(d.path(), "FindObject.Get");
            assert_eq!(d.parts[0].args.len(), 1);
            assert_eq!(d.parts[1].args.len(), 2);
            assert_eq!(eval(&d.parts[1].args[0]), V::S("Position".into()));
        }
        s => panic!("{s:?}"),
    }
    assert!(matches!(&ex.body[4], Statement::Assign { .. }));
}

#[test]
fn attribute_line_escaping() {
    let a = parse_attribute_line("text=\"&#60;&#62;\" pos=\"3:7\"").unwrap();
    assert_eq!(a[0], ("text".into(), "<>".into()));
    assert_eq!(a[1], ("pos".into(), "3:7".into()));
    let a = parse_attribute_line("text=\"&lt;&gt;&amp;&quot;&apos;&#x41;\"").unwrap();
    assert_eq!(a[0].1, "<>&\"'A");
    let line = format_attribute_line(&[("text".into(), "a<>&\"b".into())]);
    assert_eq!(line, "text=\"a&#60;&#62;&#38;&#34;b\"");
    assert_eq!(parse_attribute_line(&line).unwrap()[0].1, "a<>&\"b");
    assert!(parse_attribute_line("").unwrap().is_empty());
    for bad in [
        "text",
        "text=x",
        "text=\"x",
        "=\"x\"",
        "a=\"1\"b=\"2\"",
        "a=\"&bogus;\"",
        "a=\"&#xZZ;\"",
    ] {
        assert!(parse_attribute_line(bad).is_err(), "{bad}");
    }
}

#[test]
fn errors_with_position() {
    // Kinderzahl über das Dateiende
    let mut b = write_fsxml(&program(vec![compound(vec![])])).unwrap();
    let n = b.len();
    b[n - 4..].copy_from_slice(&5u32.to_le_bytes());
    assert!(read_fsxml(&b).is_err());
    // unbekannter Knotentyp
    let p = program(vec![compound(vec![
        Node::new("whilestmt").attr("pos", "4:2")
    ])]);
    let e = Program::from_node(&p).unwrap_err();
    assert!(e.to_string().contains("4:2"), "{e}");
    assert!(e.to_string().contains("whilestmt"), "{e}");
    // fehlerhafte Attributzeile im Binärformat
    let mut bad = Node::new("x");
    bad.attributes.push(("a".into(), "1".into()));
    let mut bytes = write_fsxml(&bad).unwrap();
    // `a="1"` → `a=x1"`
    let pos = bytes.len() - 4 - 8;
    bytes[pos] = b'x';
    assert!(read_fsxml(&bytes).is_err());
    // unausgeglichene Klammern
    for toks in [
        vec![op("("), num("1")],
        vec![num("1"), op(")")],
        vec![op("("), op(")")],
        vec![num("1"), op("+")],
        vec![num("1"), num("2")],
        vec![],
        vec![op("**"), num("1")],
    ] {
        let p = program(vec![Node::new("const")
            .child(t("ident", "C"))
            .child(expr(toks))]);
        let e = Program::from_node(&p).unwrap_err();
        assert!(e.to_string().contains("Position"), "{e}");
    }
    // falsche Signatur, Restbytes
    assert!(read_fsxml(b"FSXMLBIX").is_err());
    let mut b = write_fsxml(&program(vec![])).unwrap();
    b.push(0);
    assert!(read_fsxml(&b).is_err());
}

#[test]
fn deep_trees_are_rejected() {
    let mut n = Node::new("compoundstmt");
    for _ in 0..300 {
        n = Node::new("compoundstmt").child(n);
    }
    assert!(read_fsxml(&write_fsxml(&program(vec![n])).unwrap()).is_err());
    // sehr lange einstellige Kette
    let mut toks: Vec<Node> = (0..1000).map(|_| op("not")).collect();
    toks.push(id("True"));
    let p = program(vec![Node::new("const")
        .child(t("ident", "C"))
        .child(expr(toks))]);
    assert!(Program::from_node(&p).is_err());
}

#[test]
fn script_fuzz_never_panics() {
    let b = write_fsxml(&full_program()).unwrap();
    fuzz(&b, 3, read_program);
    fuzz(&b[..200.min(b.len())], 1, read_fsxml);
}

// ------------------------------------------------------------ v1.2: try … finally (Testfall 7)

fn try_program() -> Node {
    let call = |name: &str| Node::new("callstmt").child(id(name));
    let try_stmt = Node::new("trystmt")
        .attr("pos", "3:3")
        .child(call("BeginUpdateResources"))
        .child(
            Node::new("assignstmt")
                .child(id("State"))
                .child(expr(vec![num("1")])),
        )
        .child(
            Node::new("finallystmt")
                .attr("pos", "6:3")
                .child(call("EndUpdateResources")),
        );
    program(vec![
        Node::new("procedure")
            .child(t("name", "Execute"))
            .child(compound(vec![try_stmt])),
        compound(vec![]),
        Node::new("types"),
    ])
}

#[test]
fn try_finally_structure_and_byte_identity() {
    let bytes = write_fsxml(&try_program()).unwrap();
    let node = read_fsxml(&bytes).unwrap();
    assert_eq!(node, try_program());
    assert_eq!(write_fsxml(&node).unwrap(), bytes, "bytegleich");
    let p = Program::from_node(&node).unwrap();
    match &p.entry_point().unwrap().body[0] {
        Statement::TryFinally { body, finally } => {
            assert_eq!(body.len(), 2, "zwei flache Anweisungen");
            assert!(matches!(&body[0], Statement::Call(d) if d.path() == "BeginUpdateResources"));
            assert!(matches!(&body[1], Statement::Assign { .. }));
            assert_eq!(finally.len(), 1);
            assert!(matches!(&finally[0], Statement::Call(d) if d.path() == "EndUpdateResources"));
        }
        s => panic!("{s:?}"),
    }
    // leerer try- und finally-Teil
    let empty = Node::new("trystmt").child(Node::new("finallystmt"));
    let p = Program::from_node(&program(vec![compound(vec![empty])])).unwrap();
    assert_eq!(
        p.main[0],
        Statement::TryFinally {
            body: vec![],
            finally: vec![]
        }
    );
}

#[test]
fn try_errors_only_affect_this_script() {
    // ohne finallystmt bzw. finallystmt nicht am Ende
    for t in [
        Node::new("trystmt"),
        Node::new("trystmt").child(Node::new("exit")),
        Node::new("trystmt")
            .child(Node::new("finallystmt"))
            .child(Node::new("exit")),
    ] {
        assert!(Program::from_node(&program(vec![compound(vec![t])])).is_err());
    }
    // finallystmt allein ist keine Anweisung; exceptstmt (nicht spezifiziert) ist unbekannt
    let bad = Node::new("trystmt")
        .child(Node::new("exceptstmt").attr("pos", "9:1"))
        .child(Node::new("finallystmt"));
    let e = Program::from_node(&program(vec![compound(vec![bad])])).unwrap_err();
    assert!(
        e.to_string().contains("exceptstmt") && e.to_string().contains("9:1"),
        "{e}"
    );
    assert!(Program::from_node(&program(vec![compound(vec![Node::new("finallystmt")])])).is_err());
    // Ein fehlerhaftes Skript macht den Skin nicht unlesbar: der Container prüft keine Skripte.
    use jam_skin_format::{read_skin, write_acs5, Resource, ResourceKind, Skin};
    let mut s = Skin::new(None);
    let broken = write_fsxml(&program(vec![compound(vec![Node::new("whilestmt")])])).unwrap();
    for (name, data) in [
        ("Kaputt", broken),
        ("Gut", write_fsxml(&try_program()).unwrap()),
    ] {
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: name.into(),
            data,
        });
    }
    let l = read_skin(&write_acs5(&s, &[9; 16]).unwrap().data).unwrap();
    assert!(read_program(&l.skin.get_by_name("Kaputt").unwrap().data).is_err());
    assert!(read_program(&l.skin.get_by_name("Gut").unwrap().data).is_ok());
}
