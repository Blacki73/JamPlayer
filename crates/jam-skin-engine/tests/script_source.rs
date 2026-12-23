//! Z5: Testfälle 2, 3, 4 und 7 aus `skin-script.md` mit dem Parser des Formats
//! (`jam_skin_format::script::source`): Quelltext → Baum → Quelltext → Baum (strukturgleich) →
//! FSXMLBIN → Interpreter. Eigene Testskripte.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jam_skin_engine::script::{run, EntryArg, HostKind, HostRef, Limits, ScriptHost, Value};
use jam_skin_format::script::source::{compile, compile_fsxml, strip_positions, to_source};
use jam_skin_format::script::{read_program, Program};

#[derive(Default)]
struct Host {
    props: HashMap<(String, String), Value>,
}

impl ScriptHost for Host {
    fn find_object(&mut self, name: &str) -> Option<HostRef> {
        name.eq_ignore_ascii_case("lbl").then(|| HostRef {
            kind: HostKind::Element,
            name: "lbl".into(),
        })
    }
    fn find_resource(&mut self, _name: &str) -> Option<HostRef> {
        None
    }
    fn get(&mut self, obj: &HostRef, prop: &str) -> Result<Value, String> {
        Ok(self
            .props
            .get(&(obj.name.clone(), prop.to_ascii_lowercase()))
            .cloned()
            .unwrap_or_else(|| Value::str(format!("{}.{prop}", obj.name))))
    }
    fn set(&mut self, obj: &HostRef, prop: &str, value: &Value) -> Result<(), String> {
        self.props
            .insert((obj.name.clone(), prop.to_ascii_lowercase()), value.clone());
        Ok(())
    }
    fn call(&mut self, _obj: &HostRef, _method: &str, _args: &[Value]) -> Result<Value, String> {
        Ok(Value::Nil)
    }
    fn binding_value(&mut self, _: &str, _: &str, _: &str, _: &str) -> Result<Value, String> {
        Err("kein Provider".into())
    }
    fn config_get(&mut self, _key: &str) -> Option<Value> {
        None
    }
    fn config_set(&mut self, _key: &str, _value: Value) {}
    fn log(&mut self, _message: &str) {}
    fn now(&mut self) -> f64 {
        0.0
    }
}

/// Quelltext übersetzen; Rückwandlung und erneutes Übersetzen müssen denselben Baum liefern.
fn program(src: &str) -> Program {
    let tree = compile(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
    let text = to_source(&tree).unwrap();
    let again = compile(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(strip_positions(&again), strip_positions(&tree), "\n{text}");
    read_program(&compile_fsxml(&text).unwrap()).unwrap()
}

fn eval_with(src: &str, h: &mut Host) -> Value {
    run(
        &program(src),
        h,
        Value::Nil,
        "Execute",
        vec![],
        1,
        Limits::default(),
    )
    .unwrap_or_else(|e| panic!("{e}\n{src}"))
}

fn ev(expr: &str) -> Value {
    let src = format!("function Execute: Variant;\nbegin\n  Result := {expr};\nend;\n");
    eval_with(&src, &mut Host::default())
}

/// Testfall 2: Ausdrücke.
#[test]
fn testfall2_expressions() {
    assert_eq!(ev("1 + 2 * 3"), Value::Int(7));
    assert_eq!(ev("(1 + 2) * 3"), Value::Int(9));
    assert_eq!(ev("- 2 * 3"), Value::Int(-6));
    assert_eq!(ev("7 div 2"), Value::Int(3));
    assert_eq!(ev("7 / 2"), Value::Float(3.5));
    assert_eq!(ev("not (1 = 2)"), Value::Bool(true));
    assert_eq!(ev("$FF"), Value::Int(255));
    assert_eq!(ev("'It''s'"), Value::str("It's"));
}

/// Testfall 3 und 4: Anweisungen und Designator mit Argumenten.
#[test]
fn testfall3_statements() {
    let src = "function Twice(X: Integer): Integer;
  function Plus(Y: Integer): Integer;
  begin
    Result := Y + 0;
  end;
begin
  Result := Plus(X) * 2;
end;

procedure Bump(var N: Integer);
begin
  N := N + 100;
end;

function Execute: Variant;
var
  I, S, N: Integer;
  T: String;
begin
  S := 0;
  for I := 1 to 5 do
    S := S + I;
  if S = 15 then T := 'if' else T := 'else';
  case S mod 4 of
    1: T := T + '-eins';
    3: T := T + '-drei';
    0: T := T + '-null';
  end;
  N := 1;
  Bump(N);
  with FindObject('lbl') do
    Set('Text', T);
  Result := T + '|' + IntToStr(S) + '|' + IntToStr(Twice(4)) + '|' + IntToStr(N) + '|' +
    FindObject('lbl').Get('Text');
  exit;
  Result := 'nie';
end;
";
    let mut h = Host::default();
    assert_eq!(
        eval_with(src, &mut h),
        Value::str("if-drei|15|8|101|if-drei")
    );
}

/// Testfall 7: `finally` läuft nach normalem Ende und nach `exit`.
#[test]
fn testfall7_try_finally() {
    let src = "procedure Execute(var S: Integer);
begin
  try
    S := 1;
    if S = 1 then exit;
    S := 99;
  finally
    S := S + 10;
  end;
end;
";
    let p = program(src);
    let slot = Rc::new(RefCell::new(Value::Int(0)));
    run(
        &p,
        &mut Host::default(),
        Value::Nil,
        "Execute",
        vec![EntryArg::Ref(slot.clone())],
        1,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(*slot.borrow(), Value::Int(11));
}
