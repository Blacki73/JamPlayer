//! Tests Parser, Schreiber und Rückwandlung (Spec `skin-script.md` §Testfälle, eigene Daten).

use super::*;
use crate::script::{read_fsxml, write_fsxml, Program, Statement};

/// Kinder eines Knotens als `name[text]`-Liste.
fn shape(n: &Node) -> Vec<String> {
    n.children
        .iter()
        .map(|c| match c.text() {
            Some(t) => format!("{}[{t}]", c.name),
            None => c.name.clone(),
        })
        .collect()
}

/// Ausdruck `e` übersetzen (in einer Zuweisung) und dessen `expr`-Knoten liefern.
fn expr_of(e: &str) -> Node {
    let root = compile(&format!("procedure Execute;\nbegin\n  x := {e};\nend;\n")).unwrap();
    root.children[0].children[1].children[0].children[1].clone()
}

/// Round-Trip Baum → Text → Baum strukturgleich (ohne Positionen).
fn round_trip(root: &Node) -> String {
    let text = to_source(root).unwrap();
    let again = compile(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(strip_positions(&again), strip_positions(root), "\n{text}");
    // ein zweites Mal: Text unverändert (einheitliche Formatierung)
    assert_eq!(to_source(&again).unwrap(), text);
    text
}

const ALL: &str = "const
  Max = 5;
  Name = 'It''s';

function Sum(A, B: Integer): Integer;
begin
  Result := A + B;
end;

procedure Inc2(var I: Integer; const S: String);
var
  K: Integer;
  T, U: Double;
  function Twice(X: Integer): Integer;
  begin
    Result := X * 2;
  end;
begin
  I := I + Twice(1);
end;

procedure Execute(Sender, Arguments: TComponent);
var
  I, S: Integer;
begin
  S := 0;
  for I := 1 to Max do
    S := S + I;
  for I := 5 downto 1 do begin
    S := S - 1;
  end;
  if (S > 3) and not (S = 4) then
    Sender.Set('Text', IntToStr(S))
  else begin
    exit;
  end;
  case S mod 3 of
    0: S := 1;
    1, 2: begin
      S := -S * 2;
    end;
  else
    S := 0;
  end;
  while S < 10 do
    S := S + 1;
  repeat
    S := S - 1;
  until S <= 0;
  with FindObject('Display') do
    Set('Visible', True);
  try
    FindObject('x').Get('Position');
    Inc2(S, 'a'#13'b');
  finally
    S := $FF div 7 mod 2 shl 1;
  end;
  S := Spectrum[0, S] / 2.5e3;
end;

begin
  Execute(nil, nil);
end.
";

/// Testfall 1: minimaler Baum `program(compoundstmt, types)` lesen/schreiben bytegleich.
#[test]
fn minimal_program() {
    let root = compile("").unwrap();
    assert_eq!(shape(&root), ["compoundstmt", "types"]);
    let bytes = compile_fsxml("  { nur Kommentar }\n").unwrap();
    let manual = write_fsxml(
        &Node::new("program")
            .child(Node::new("compoundstmt"))
            .child(Node::new("types")),
    )
    .unwrap();
    assert_eq!(bytes, manual);
    assert_eq!(write_fsxml(&read_fsxml(&bytes).unwrap()).unwrap(), bytes);
    assert_eq!(to_source(&root).unwrap(), "");
}

/// Testfall 2: Ausdrücke als flache Tokenfolge (Infix, Klammern als `op`, `unminus`).
#[test]
fn expressions() {
    assert_eq!(
        shape(&expr_of("1 + 2 * 3")),
        ["number[1]", "op[+]", "number[2]", "op[*]", "number[3]"]
    );
    assert_eq!(
        shape(&expr_of("(1 + 2) * 3")),
        [
            "op[(]",
            "number[1]",
            "op[+]",
            "number[2]",
            "op[)]",
            "op[*]",
            "number[3]"
        ]
    );
    assert_eq!(
        shape(&expr_of("- 2 * 3")),
        ["op[unminus]", "number[2]", "op[*]", "number[3]"]
    );
    assert_eq!(
        shape(&expr_of("7 DIV 2")),
        ["number[7]", "op[div]", "number[2]"]
    );
    assert_eq!(
        shape(&expr_of("7 / 2")),
        ["number[7]", "op[/]", "number[2]"]
    );
    assert_eq!(
        shape(&expr_of("not (1 = 2)")),
        [
            "op[not]",
            "op[(]",
            "number[1]",
            "op[=]",
            "number[2]",
            "op[)]"
        ]
    );
    assert_eq!(shape(&expr_of("$FF")), ["number[$FF]"]);
    assert_eq!(shape(&expr_of("'It''s'")), ["string['It''s']"]);
    // Auswertung nach Pascal-Vorrang durch den Leser
    let root = compile("procedure Execute;\nbegin\n  x := - 2 * 3 + 1;\nend;\n").unwrap();
    let p = Program::from_node(&root).unwrap();
    let Statement::Assign { value, .. } = &p.routines[0].body[0] else {
        panic!()
    };
    assert!(matches!(
        value,
        crate::script::Expr::Binary {
            op: crate::script::BinaryOp::Add,
            ..
        }
    ));
}

/// Testfall 3 und 7: alle Anweisungen; der Leser akzeptiert den Baum.
#[test]
fn statements_and_try() {
    let root = compile(ALL).unwrap();
    let p = Program::from_node(&root).unwrap();
    assert_eq!(p.consts.len(), 2);
    assert_eq!(p.routines.len(), 3);
    let exec = p.entry_point().unwrap();
    assert_eq!(exec.params.len(), 1);
    assert_eq!(exec.params[0].group.names.len(), 2);
    let inc2 = p.routine("Inc2").unwrap();
    assert!(inc2.params[0].by_ref && !inc2.params[1].by_ref);
    assert_eq!(inc2.nested.len(), 1);
    assert_eq!(p.main.len(), 1);
    // Knotenformen
    let ex = &root.children[4];
    assert_eq!(ex.name, "procedure");
    let body = ex.children.last().unwrap();
    let names: Vec<&str> = body.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "assignstmt",
            "forstmt",
            "forstmt",
            "ifstmt",
            "casestmt",
            "whilestmt",
            "repeatstmt",
            "with",
            "trystmt",
            "assignstmt"
        ]
    );
    assert_eq!(body.children[2].text(), Some("downto"));
    let tr = &body.children[8];
    assert_eq!(shape(tr), ["callstmt", "callstmt", "finallystmt"]);
    let case = &body.children[4];
    assert_eq!(
        shape(case),
        ["expr", "caseselector", "caseselector", "elsestmt"]
    );
    assert_eq!(shape(&case.children[2].children[0]), ["expr", "expr"]);
    // Testfall 7: trystmt mit zwei flachen Anweisungen, Lesen/Schreiben bytegleich
    let bytes = write_fsxml(&root).unwrap();
    assert_eq!(write_fsxml(&read_fsxml(&bytes).unwrap()).unwrap(), bytes);
}

/// Testfall 4: Designator mit Argumenten an mehreren Gliedern.
#[test]
fn designator_chain() {
    let e = expr_of("FindObject('x').Get('Position').Items(1, 2).Name");
    let d = &e.children[0];
    assert_eq!(d.name, "dsgn");
    assert_eq!(
        shape(d),
        [
            "node[FindObject]",
            "expr",
            "node[Get]",
            "expr",
            "node[Items]",
            "expr",
            "expr",
            "node[Name]"
        ]
    );
    let root =
        compile("procedure Execute;\nbegin\n  x := FindObject('x').Get('Position');\nend;\n")
            .unwrap();
    assert!(to_source(&root)
        .unwrap()
        .contains("x := FindObject('x').Get('Position');"));
}

/// Testfall 5: Maskierung in der Attributzeile (`<`, `>`, `&`, `"`) beim Schreiben und Lesen.
#[test]
fn masking() {
    let root = compile("procedure Execute;\nbegin\n  if a < b then x := '<&\">';\nend;\n").unwrap();
    let bytes = write_fsxml(&root).unwrap();
    let back = read_fsxml(&bytes).unwrap();
    assert_eq!(back, root);
    let units: Vec<u16> = bytes[8..]
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c.get(1).copied().unwrap_or(0)]))
        .collect();
    let text = String::from_utf16_lossy(&units);
    assert!(text.contains("&#60;"), "{text}");
    assert!(!text.contains("text=\"<\""));
}

/// Positionen: Blätter = Spalte hinter dem Token (§1 Beispiel `Execute` → 1:18), `expr` mit
/// `pos` (Anfang) und `pos1` (Ende).
#[test]
fn positions() {
    let root =
        compile("procedure Execute(Sender, Arguments: TComponent);\nbegin\n  X := 12 + Y;\nend;\n")
            .unwrap();
    let name = &root.children[0].children[0];
    assert_eq!(name.get("text"), Some("Execute"));
    assert_eq!(name.get("pos"), Some("1:18"));
    let assign = &root.children[0].children[2].children[0];
    let e = &assign.children[1];
    assert_eq!(e.get("pos"), Some("3:8"));
    assert_eq!(e.get("pos1"), Some("3:14"));
    assert_eq!(e.children[0].get("pos"), Some("3:10"));
    assert_eq!(assign.children[0].children[0].get("pos"), Some("3:4"));
}

/// Testfall 6 (Quelltext): Fehler mit Zeile, Spalte und Meldung, keine Panik.
#[test]
fn errors_with_position() {
    let cases: &[(&str, u32, u32, &str)] = &[
        (
            "procedure Execute;\nbegin\n  x := (1 + 2;\nend;\n",
            3,
            14,
            "„)“ erwartet",
        ),
        (
            "procedure Execute;\nbegin\n  x := 1 + ;\nend;\n",
            3,
            12,
            "Operand erwartet",
        ),
        (
            "procedure Execute;\nbegin\n  x := 1\n  y := 2;\nend;\n",
            4,
            3,
            "„;“ oder „end“",
        ),
        (
            "procedure Execute;\nbegin\n  x := 'abc;\nend;\n",
            3,
            8,
            "nicht abgeschlossen",
        ),
        (
            "procedure Execute;\nbegin\n  x = 1;\nend;\n",
            3,
            5,
            "„:=“ erwartet",
        ),
        (
            "procedure Execute;\nbegin\n  x := 1 ? 2;\nend;\n",
            3,
            10,
            "unerwartetes Zeichen",
        ),
        (
            "procedure Execute;\nbegin\n  { offen\nend;\n",
            3,
            3,
            "Kommentar",
        ),
        ("var X: Integer;\n", 1, 1, "globale Variablen"),
        ("procedure Execute;\nbegin\n  x := 1;\n", 4, 1, "Textende"),
        (
            "procedure Execute;\nbegin\n  Format('%d', [1]);\nend;\n",
            3,
            16,
            "Feld-Literale",
        ),
        (
            "procedure Execute;\nbegin\n  try x := 1; except end;\nend;\n",
            3,
            15,
            "except",
        ),
        ("procedure begin;\nbegin\nend;\n", 1, 11, "Name der Routine"),
    ];
    for (src, line, col, msg) in cases {
        let e = compile(src).expect_err(src);
        assert_eq!((e.line, e.column), (*line, *col), "{src}: {e}");
        assert!(e.message.contains(msg), "{src}: {e}");
    }
    // sehr tief verschachtelt: Fehler statt Stapelüberlauf
    let deep = format!(
        "procedure Execute;\nbegin\n  x := {}1{};\nend;\n",
        "(".repeat(5000),
        ")".repeat(5000)
    );
    assert!(compile(&deep)
        .unwrap_err()
        .message
        .contains("verschachtelt"));
}

/// Round-Trip Baum → Text → Baum strukturgleich, Text einheitlich eingerückt.
#[test]
fn round_trip_all_forms() {
    let root = compile(ALL).unwrap();
    let text = round_trip(&root);
    assert!(text.starts_with(
        "const\n  Max = 5;\n  Name = 'It''s';\n\nfunction Sum(A, B: Integer): Integer;\n"
    ));
    assert!(text.contains("procedure Inc2(var I: Integer; S: String);\nvar\n  K: Integer;\n"));
    assert!(text.contains(
        "  function Twice(X: Integer): Integer;\n  begin\n    Result := X * 2;\n  end;\n"
    ));
    assert!(text.contains("  if (S > 3) and not (S = 4) then\n    Sender.Set('Text', IntToStr(S))\n  else begin\n    exit;\n  end;\n"));
    assert!(text
        .contains("    1, 2: begin\n      S := -S * 2;\n    end;\n  else\n    S := 0;\n  end;\n"));
    assert!(text.contains("  for I := 5 downto 1 do begin\n"));
    assert!(text.contains("  repeat\n    S := S - 1;\n  until S <= 0;\n"));
    assert!(text.contains("    S := $FF div 7 mod 2 shl 1;\n"));
    assert!(text.contains("  S := Spectrum(0, S) / 2.5e3;\n"));
    assert!(text.ends_with("begin\n  Execute(nil, nil);\nend.\n"));
    // handgebauter Baum in der beobachteten Form (Operatoren klein, `unminus`, ohne Positionen)
    let leaf = |n: &str, t: &str| Node::new(n).attr("text", t);
    let tree = Node::new("program")
        .child(
            Node::new("procedure")
                .child(leaf("name", "Execute"))
                .child(
                    Node::new("parameters").child(Node::new("varparams")).child(
                        Node::new("var")
                            .child(leaf("ident", "State"))
                            .child(leaf("type", "Integer")),
                    ),
                )
                .child(
                    Node::new("compoundstmt").child(
                        Node::new("assignstmt")
                            .child(Node::new("dsgn").child(leaf("node", "State")))
                            .child(
                                Node::new("expr")
                                    .child(leaf("op", "unminus"))
                                    .child(Node::new("dsgn").child(leaf("node", "State")))
                                    .child(leaf("op", "div"))
                                    .child(leaf("number", "2")),
                            ),
                    ),
                ),
        )
        .child(Node::new("compoundstmt"))
        .child(Node::new("types"));
    let text = round_trip(&tree);
    assert_eq!(
        text,
        "procedure Execute(var State: Integer);\nbegin\n  State := -State div 2;\nend;\n"
    );
    // unbekannte Knoten: Fehler statt Panik
    let bad = Node::new("program").child(Node::new("gibtsnicht"));
    assert!(to_source(&bad).unwrap_err().contains("gibtsnicht"));
}

/// Hervorhebung: Token-Arten (Schlüsselwörter, Zeichenketten, Zahlen, Kommentare).
#[test]
fn highlight_kinds() {
    let src = "begin { c } x := 'a''b' + $1F; // r\n(* m *) end 1.5 ?";
    let kinds: Vec<(TokenKind, &str)> = highlight(src)
        .iter()
        .map(|s| (s.kind, &src[s.start..s.end]))
        .collect();
    use TokenKind::*;
    assert_eq!(
        kinds,
        [
            (Keyword, "begin"),
            (Comment, "{ c }"),
            (Ident, "x"),
            (Symbol, ":="),
            (Str, "'a''b'"),
            (Symbol, "+"),
            (Number, "$1F"),
            (Symbol, ";"),
            (Comment, "// r"),
            (Comment, "(* m *)"),
            (Keyword, "end"),
            (Number, "1.5"),
            (Error, "?"),
        ]
    );
    assert!(has_comments(src));
    assert!(!has_comments("begin end."));
    // offene Zeichenkette und offener Kommentar
    let k: Vec<TokenKind> = highlight("x := 'ab\ny { z")
        .iter()
        .map(|s| s.kind)
        .collect();
    assert_eq!(k, [Ident, Symbol, Error, Ident, Error]);
}
