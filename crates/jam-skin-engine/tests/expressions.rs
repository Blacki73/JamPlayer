//! Binding-Ausdrücke (`docs/spec/skin-binding-expressions.md` v0.2, Testfälle 1 (Auswahl der
//! Formen aus §1), 2, 3, 4 und 5). Alle Ausdrücke synthetisch.

use jam_skin_engine::{ExprContext, ExprValue, Expression};

fn run(src: &str, value: i64) -> ExprValue {
    Expression::parse(src)
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .eval(&ExprContext::with_value(ExprValue::Int(value)))
}

fn int(src: &str, value: i64) -> i64 {
    match run(src, value) {
        ExprValue::Int(v) => v,
        other => panic!("{src}: {other:?}"),
    }
}

/// Testfall 1 (Auswahl): Formen aus §1 für Value = 0, 1, 2, 7.
#[test]
fn observed_forms() {
    let cases: &[(&str, [i64; 4])] = &[
        ("(value + 1) MOD 3", [1, 2, 0, 2]),
        ("(Value + 1) mod 2", [1, 0, 1, 0]),
        ("NOT Value", [1, 0, 0, 0]),
        (" NOT Value", [1, 0, 0, 0]),
        ("Value = 1", [0, 1, 0, 0]),
        ("Value=1", [0, 1, 0, 0]),
        ("Value <> 0", [0, 1, 1, 1]),
        ("Value + 1", [1, 2, 3, 8]),
        ("If(Value = 100,0,Value)", [0, 1, 2, 7]),
        ("0", [0; 4]),
        ("2", [2; 4]),
        ("(Value> 1) AND (Value <3)", [0, 0, 1, 0]),
        ("Value DIV 2", [0, 0, 1, 3]),
        ("Value * 2 - 1", [-1, 1, 3, 13]),
        ("Value <= 1", [1, 1, 0, 0]),
        ("Value >= 2", [0, 0, 1, 1]),
        ("Abs(Value - 2)", [2, 1, 0, 5]),
        ("Round(Value / 2)", [0, 1, 1, 4]),
        ("Value OR 8", [8, 9, 10, 15]),
        ("Value XOR 1", [1, 0, 3, 6]),
    ];
    for (src, want) in cases {
        for (k, v) in [0, 1, 2, 7].iter().enumerate() {
            assert_eq!(int(src, *v), want[k], "{src} mit Value = {v}");
        }
    }
}

/// Testfall 2: Operatoren.
#[test]
fn operators() {
    assert_eq!(int("NOT 3", 0), 0);
    assert_eq!(int("NOT 0", 0), 1);
    assert_eq!(int("5 AND 3", 0), 1);
    assert_eq!(int("(1>0) AND (2>1)", 0), 1);
    assert_eq!(int("7 DIV 2", 0), 3);
    assert_eq!(int("-7 DIV 2", 0), -3);
    assert_eq!(int("-7 MOD 2", 0), -1);
    // Rangfolge wie in Pascal
    assert_eq!(int("1 + 2 * 3", 0), 7);
    assert_eq!(int("1 + 2 = 3", 0), 1);
    // Division durch 0 und MOD 0 ergeben 0 (§5)
    assert_eq!(int("Value DIV 0", 5), 0);
    assert_eq!(int("Value MOD 0", 5), 0);
    assert_eq!(int("Value / 0", 5), 0);
    // „/“ und Log10 liefern Gleitkommazahlen
    assert_eq!(run("7 / 2", 0), ExprValue::Float(3.5));
    assert_eq!(run("Log10(Value)", 100), ExprValue::Float(2.0));
    assert_eq!(run("1.5 + 1", 0), ExprValue::Float(2.5));
    // Variablen ohne Belegung gelten als 0
    assert_eq!(int("Value + ScrollDelta", 4), 4);
    let ctx = ExprContext {
        value: ExprValue::Int(4),
        scroll_delta: Some(ExprValue::Int(-2)),
        current_value: Some(ExprValue::Int(9)),
        inputs: Vec::new(),
    };
    let e = Expression::parse("value + scrolldelta + CURRENTVALUE").unwrap();
    assert_eq!(e.eval(&ctx), ExprValue::Int(11));
    // Zeichenketten [UNBESTÄTIGT]
    assert_eq!(run("If('', 1, 2)", 0), ExprValue::Int(2));
    assert_eq!(run("'a''b'", 0), ExprValue::Text("a'b".into()));
}

/// Testfall 3: If.
#[test]
fn if_function() {
    assert_eq!(int("If(Value = 100,0,Value)", 100), 0);
    assert_eq!(int("If(Value = 100,0,Value)", 50), 50);
    assert_eq!(int("if(value, 10, 20)", 0), 20);
}

/// Testfall 4: Fehler beim Übersetzen, kein Absturz.
#[test]
fn errors() {
    for src in [
        "Value +",
        "Foo + 1",
        "(Value + 1",
        "Value + 1)",
        "If(Value, 1)",
        "Bar(1)",
        "Value $ 1",
        "'offen",
        "",
    ] {
        assert!(Expression::parse(src).is_err(), "{src}");
    }
}

/// `Value1`…`Value9` (Operator-Provider, `skin-data-providers.md` §9.1 v0.12).
#[test]
fn input_variables() {
    let mut ctx = ExprContext::with_value(ExprValue::Int(0));
    ctx.inputs = vec![ExprValue::Int(1), ExprValue::Int(0), ExprValue::Int(2)];
    let e = |s: &str| Expression::parse(s).unwrap().eval(&ctx);
    assert_eq!(e("Value1 or Value2"), ExprValue::Int(1));
    assert_eq!(e("Value1-Value2"), ExprValue::Int(1));
    assert_eq!(e("If(Value1=0,Value2,Value3=2)"), ExprValue::Int(1));
    assert_eq!(e("value9"), ExprValue::Int(0));
    assert!(Expression::parse("Value0").is_err());
    assert!(Expression::parse("Value10").is_err());
}

/// Testfall 5, Nachtrag v0.2 (BUG-056, R2): ungeklammerte Vergleiche neben `AND`/`OR`
/// gelingen erst mit der Ersatz-Rangfolge; Pascal-übersetzbare behalten ihre Bedeutung.
#[test]
fn relaxed_precedence() {
    let src = "Value > 0 AND Value < 39";
    assert!(Expression::parse(src).unwrap().relaxed());
    assert_eq!(int(src, 0), 0);
    assert_eq!(int(src, 5), 1);
    assert_eq!(int(src, 39), 0);
    let three = Expression::parse("Value1 = 0 AND Value2 = 2 AND Value3 = 0").unwrap();
    assert!(three.relaxed());
    for (a, b, c, want) in [(0, 2, 0, 1), (1, 2, 0, 0), (0, 1, 0, 0), (0, 2, 3, 0)] {
        let mut ctx = ExprContext::with_value(ExprValue::Int(0));
        ctx.inputs = vec![ExprValue::Int(a), ExprValue::Int(b), ExprValue::Int(c)];
        assert_eq!(three.eval(&ctx), ExprValue::Int(want), "{a}/{b}/{c}");
    }
    // Pascal-Bedeutung bleibt: (5 AND 3) = 1
    let p = Expression::parse("5 AND 3 = 1").unwrap();
    assert!(!p.relaxed());
    assert_eq!(int("5 AND 3 = 1", 0), 1);
    assert!(!Expression::parse("(Value> 1) AND (Value <3)")
        .unwrap()
        .relaxed());
    // OR/XOR schwächer als AND, Vergleiche in Klammern und Funktionsargumenten
    assert_eq!(int("Value = 1 OR Value = 2 AND Value = 3", 2), 0);
    assert_eq!(int("Value = 1 OR Value = 2 AND Value = 3", 1), 1);
    assert_eq!(int("If(Value > 0 AND Value < 10, 7, 8)", 3), 7);
    assert_eq!(int("NOT (Value > 0 AND Value < 10)", 30), 1);
    // scheitern beide, bleibt es ein Fehler (der des ersten Versuchs)
    assert!(Expression::parse("Value > 0 AND").is_err());
    assert!(Expression::parse("Value < 1 < 2 AND Value").is_err());
}

/// BUG-050 (H1-Fund `skin-expr`): tausende `(` ließen den Parser rekursiv den Stapel
/// überlaufen (Abbruch des Programms). Jetzt Fehler ab der Tiefe 64; lange Ketten ab 1024
/// Operationen; normale Ausdrücke bleiben unberührt.
#[test]
fn deep_and_long_expressions_are_errors() {
    use jam_skin_engine::expr::{MAX_DEPTH, MAX_NODES};
    let deep = "(".repeat(6000) + "1" + &")".repeat(6000);
    assert!(Expression::parse(&deep).is_err());
    assert!(Expression::parse(&"not -".repeat(5000)).is_err());
    assert!(Expression::parse(&format!(
        "Min({}1{})",
        "Abs(".repeat(5000),
        ")".repeat(5000)
    ))
    .is_err());
    let ok = "(".repeat(MAX_DEPTH - 2) + "Value" + &")".repeat(MAX_DEPTH - 2);
    assert_eq!(int(&ok, 3), 3);
    let chain = vec!["1"; MAX_NODES + 2].join("+");
    assert!(Expression::parse(&chain).is_err());
    let chain = vec!["1"; MAX_NODES + 1].join("+");
    assert_eq!(int(&chain, 0), MAX_NODES as i64 + 1);
}
