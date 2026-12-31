//! Skript-Interpreter (Phase 5 Schritt 3n): Sprache, globale Funktionen
//! (`skin-script-runtime.md` §4, Testfälle 1–5) gegen einen Test-Host. Die Skripte werden als
//! Pascal-Quelltext notiert, mit dem eigenen Schreiber nach FSXMLBIN übersetzt und wieder
//! eingelesen.

#[path = "common/pascal.rs"]
mod pascal;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jam_skin_engine::script::{
    args_object, run, EntryArg, HostKind, HostRef, Limits, Obj, RunError, ScriptHost, Value,
    VisData,
};
use jam_skin_format::script::{read_program, Program};

#[derive(Default)]
struct TestHost {
    log: Vec<String>,
    props: HashMap<(String, String), Value>,
    config: HashMap<String, Value>,
    calls: Vec<String>,
}

impl ScriptHost for TestHost {
    fn find_object(&mut self, name: &str) -> Option<HostRef> {
        ["lbl", "prvTest", "acPlay"]
            .iter()
            .find(|n| n.eq_ignore_ascii_case(name))
            .map(|n| HostRef {
                kind: if n.starts_with("ac") {
                    HostKind::Action
                } else {
                    HostKind::Element
                },
                name: (*n).to_owned(),
            })
    }
    fn find_resource(&mut self, name: &str) -> Option<HostRef> {
        (name == "Skin.Color.Main").then(|| HostRef {
            kind: HostKind::Resource,
            name: name.to_owned(),
        })
    }
    fn get(&mut self, obj: &HostRef, prop: &str) -> Result<Value, String> {
        if prop.eq_ignore_ascii_case("name") {
            return Ok(Value::str(&obj.name));
        }
        Ok(self
            .props
            .get(&(obj.name.clone(), prop.to_ascii_lowercase()))
            .cloned()
            .unwrap_or_default())
    }
    fn set(&mut self, obj: &HostRef, prop: &str, value: &Value) -> Result<(), String> {
        self.props
            .insert((obj.name.clone(), prop.to_ascii_lowercase()), value.clone());
        Ok(())
    }
    fn call(&mut self, obj: &HostRef, method: &str, _args: &[Value]) -> Result<Value, String> {
        self.calls.push(format!("{}.{method}", obj.name));
        Ok(Value::Nil)
    }
    fn binding_value(
        &mut self,
        source: &str,
        pin: &str,
        expression: &str,
        _text_format: &str,
    ) -> Result<Value, String> {
        if source != "prvTest" || pin != "Value" {
            return Err(format!("{source}.{pin} unbekannt"));
        }
        // Test-Provider: Wert 21; Ausdruck „Value * 2“ verdoppelt
        Ok(match expression {
            "" => Value::Int(21),
            "Value * 2" => Value::Int(42),
            e => return Err(format!("Ausdruck {e} unbekannt")),
        })
    }
    fn config_get(&mut self, key: &str) -> Option<Value> {
        self.config.get(key).cloned()
    }
    fn config_set(&mut self, key: &str, value: Value) {
        self.config.insert(key.to_owned(), value);
    }
    fn log(&mut self, message: &str) {
        self.log.push(message.to_owned());
    }
    fn now(&mut self) -> f64 {
        // 17.12.2026 12:00
        46_373.5
    }
}

/// Quelltext → FSXMLBIN (eigener Schreiber) → Syntaxbaum.
fn program(src: &str) -> Program {
    read_program(&pascal::fsxml(src)).expect("Programm lesen")
}

/// Ruft `function Execute: Variant` des Skripts auf.
fn eval_fn(src: &str) -> Result<Value, RunError> {
    let p = program(src);
    let mut h = TestHost::default();
    run(
        &p,
        &mut h,
        Value::Nil,
        "Execute",
        vec![],
        7,
        Limits::default(),
    )
}

/// Wert eines einzelnen Ausdrucks.
fn ev(expr: &str) -> Value {
    let src = format!("function Execute: Variant; begin Result := {expr}; end;");
    eval_fn(&src).unwrap_or_else(|e| panic!("{expr}: {e}"))
}

fn text(expr: &str) -> String {
    ev(expr).to_text()
}

#[test]
fn testfall1_strings() {
    assert_eq!(text("Copy('abc', 2, 5)"), "bc");
    assert_eq!(text("Copy('abc', 0, 2)"), "ab");
    assert_eq!(text("Copy('abc', 4, 1)"), "");
    assert_eq!(ev("Pos('x', 'abc')"), Value::Int(0));
    assert_eq!(ev("Pos('c', 'abc')"), Value::Int(3));
    assert_eq!(ev("Length('äbc')"), Value::Int(3));
    assert_eq!(text("Uppercase('aB')"), "AB");
    assert_eq!(text("Lowercase('aB')"), "ab");
    assert_eq!(ev("CompareText('abc', 'ABC')"), Value::Int(0));
    assert_eq!(ev("CompareText('a', 'B')"), Value::Int(-1));
    assert_eq!(text("Chr(65)"), "A");
    assert_eq!(ev("Ord('A')"), Value::Int(65));
    assert_eq!(text("Trim('  x ')"), "x");
    let src = "function Execute: Variant; var s: string; begin
        s := 'Hallo'; Delete(s, 2, 3); Insert('xy', s, 2); SetLength(s, 6); Result := s + '|' + s[2];
        end;";
    assert_eq!(eval_fn(src).unwrap(), Value::str("Hxyo  |x"));
}

#[test]
fn testfall1_conversion() {
    assert_eq!(text("IntToStr(-12)"), "-12");
    assert_eq!(text("FloatToStr(1.5)"), "1.5");
    assert_eq!(text("FloatToStr(1 / 3)"), "0.333333333333333");
    assert_eq!(text("FloatToStr(0.00001)"), "1E-5");
    assert_eq!(text("BoolToStr(True, True)"), "True");
    assert_eq!(text("BoolToStr(False)"), "0");
    assert_eq!(ev("StrToInt('$1F')"), Value::Int(31));
    assert_eq!(ev("StrToFloat('2.5')"), Value::Float(2.5));
    assert_eq!(ev("StrToBool('true')"), Value::Bool(true));
    assert_eq!(ev("ValidInt('12a')"), Value::Bool(false));
    assert_eq!(ev("ValidFloat('1.25')"), Value::Bool(true));
    assert!(eval_fn("function Execute: Variant; begin Result := StrToInt('x'); end;").is_err());
    assert_eq!(text("Format('%d-%s', 5, 'a')"), "5-a");
    assert_eq!(
        text("Format('%.2f|%5d|%-3s|%x', 3.14159, 42, 'ab', 255)"),
        "3.14|   42|ab |FF"
    );
    assert_eq!(
        text("Format('%.3d %n %%', 7, 1234567.5)"),
        "007 1,234,567.50 %"
    );
    assert_eq!(text("FormatFloat('0.00', 2.5)"), "2.50");
    assert_eq!(text("FormatFloat('#,##0.0', 12345.67)"), "12,345.7");
    assert_eq!(text("FormatFloat('000', 7)"), "007");
    assert_eq!(text("FormatFloat('0.##', 1.5)"), "1.5");
    assert_eq!(text("FormatFloat('0;(0)', -3)"), "(3)");
    assert_eq!(text("FormatMaskText('000-000;0;_', '12345')"), "123-45_");
    assert_eq!(text("URLEscape('a b&c')"), "a%20b%26c");
    assert_eq!(text("VarToStr(nil)"), "");
}

#[test]
fn testfall1_math() {
    assert_eq!(ev("Abs(-3)"), Value::Int(3));
    assert_eq!(ev("Round(2.5)"), Value::Int(2));
    assert_eq!(ev("Round(3.5)"), Value::Int(4));
    assert_eq!(ev("Round(-2.5)"), Value::Int(-2));
    assert_eq!(ev("Trunc(-2.7)"), Value::Int(-2));
    assert_eq!(ev("Int(2.7)"), Value::Float(2.0));
    assert_eq!(ev("Sqr(4)"), Value::Int(16));
    assert_eq!(ev("Sqrt(16)"), Value::Float(4.0));
    assert_eq!(ev("Power(2, 10)"), Value::Float(1024.0));
    assert_eq!(ev("Min(3, 2)"), Value::Int(2));
    assert_eq!(ev("Max(3, 2.5)"), Value::Int(3));
    assert_eq!(ev("7 div 2"), Value::Int(3));
    assert_eq!(ev("-7 mod 2"), Value::Int(-1));
    assert_eq!(ev("7 / 2"), Value::Float(3.5));
    assert_eq!(ev("6 and 3"), Value::Int(2));
    assert_eq!(ev("True xor False"), Value::Bool(true));
    assert_eq!(ev("not 0"), Value::Int(-1));
    assert_eq!(ev("1 shl 4"), Value::Int(16));
    assert!(eval_fn("function Execute: Variant; begin Result := 1 div 0; end;").is_err());
    let pi = ev("Pi").to_float().unwrap();
    assert!((pi - std::f64::consts::PI).abs() < 1e-12);
    assert!(eval_fn("function Execute: Variant; begin Result := Ln(0); end;").is_err());
    // Random reproduzierbar je Startwert, 0 ≤ x < 1
    let a = eval_fn("function Execute: Variant; begin Result := Random; end;").unwrap();
    let b = eval_fn("function Execute: Variant; begin Result := Random; end;").unwrap();
    assert_eq!(a, b);
    let r = a.to_float().unwrap();
    assert!((0.0..1.0).contains(&r));
    let n = ev("Random(6)").to_int().unwrap();
    assert!((0..6).contains(&n));
}

#[test]
fn testfall1_date() {
    assert_eq!(ev("EncodeDate(1899, 12, 30)"), Value::Float(0.0));
    assert_eq!(ev("EncodeDate(2000, 1, 1)"), Value::Float(36_526.0));
    assert_eq!(ev("EncodeTime(12, 0, 0, 0)"), Value::Float(0.5));
    assert!(
        eval_fn("function Execute: Variant; begin Result := EncodeDate(2001, 2, 29); end;")
            .is_err()
    );
    assert_eq!(text("DateToStr(EncodeDate(2026, 12, 17))"), "2026-12-17");
    assert_eq!(text("TimeToStr(EncodeTime(9, 5, 7, 0))"), "09:05:07");
    assert_eq!(
        text("FormatDateTime('dddd, d. mmmm yyyy hh:nn', EncodeDate(2026, 12, 17) + EncodeTime(8, 30, 0, 0))"),
        "Thursday, 17. December 2026 08:30"
    );
    assert_eq!(
        text("FormatDateTime('h:mm am/pm', EncodeTime(15, 4, 0, 0))"),
        "3:04 pm"
    );
    assert_eq!(ev("DayOfWeek(EncodeDate(2026, 12, 20))"), Value::Int(1));
    assert_eq!(ev("DaysInMonth(2024, 2)"), Value::Int(29));
    assert_eq!(ev("IsLeapYear(1900)"), Value::Bool(false));
    assert_eq!(text("DateTimeToStr(Now)"), "2026-12-17 12:00:00");
    assert_eq!(ev("Date"), Value::Float(46_373.0));
    assert_eq!(ev("StrToDate('2000-01-02')"), Value::Float(36_527.0));
    assert_eq!(ev("StrToTime('06:00')"), Value::Float(0.25));
    let src = "function Execute: Variant; var y, m, d, h, mi, s, ms: Integer; begin
        DecodeDate(EncodeDate(2024, 2, 29), y, m, d);
        DecodeTime(EncodeTime(23, 59, 58, 999), h, mi, s, ms);
        Result := Format('%d.%d.%d %d:%d:%d.%d', d, m, y, h, mi, s, ms);
        end;";
    assert_eq!(eval_fn(src).unwrap(), Value::str("29.2.2024 23:59:58.999"));
}

#[test]
fn testfall1_colors() {
    assert_eq!(ev("HSVToColor(0, 1, 1)"), Value::Int(0xFFFF_0000));
    assert_eq!(text("ColorToString($FF102030)"), "FF102030");
    assert_eq!(ev("StringToColor('FF102030')"), Value::Int(0xFF10_2030));
    assert_eq!(ev("ARGBToColor(128, 1, 2, 3)"), Value::Int(0x8001_0203));
    assert_eq!(ev("HSLToColor(0, 1, 0.5)"), Value::Int(0xFFFF_0000));
    assert_eq!(
        ev("HSLToColorA(1 / 3, 1, 0.5, 16)"),
        Value::Int(0x1000_FF00)
    );
    assert_eq!(ev("HSVToColorA(240, 1, 1, 0)"), Value::Int(0x0000_00FF));
    let src = "function Execute: Variant; var a, r, g, b: Integer; h, s, v, l: Double; begin
        ColorToARGB($80102030, a, r, g, b);
        ColorToHSV($FF00FF00, h, s, v);
        ColorToHSL($FF0000FF, h, s, l);
        Result := Format('%d %d %d %d|%g %g %g', a, r, g, b, h, s, l);
        ColorToHSV($FF00FF00, h, s, v);
        Result := Result + '|' + FloatToStr(h);
        end;";
    assert_eq!(
        eval_fn(src).unwrap(),
        Value::str("128 16 32 48|0.666666666666667 1 0.5|120")
    );
}

#[test]
fn statements() {
    let src = "
    const K = 3;
    function Twice(x: Integer): Integer;
    begin Result := x * 2; end;
    procedure Swap(var a, b: Integer);
    var t: Integer;
    begin t := a; a := b; b := t; end;
    function Execute: Variant;
    var i, j, n: Integer; s: string;
      function Inner(k: Integer): Integer;
      begin Result := k + n; end;
    begin
      n := 0;
      for i := 1 to 4 do n := n + i;
      for i := 3 downto 1 do s := s + IntToStr(i);
      while n < 20 do Inc(n, K);
      repeat Dec(n) until n mod 5 = 0;
      i := 1; j := 2; Swap(i, j);
      case j of
        0: s := s + 'null';
        1, 2: s := s + '-eins';
      else
        s := s + '-sonst';
      end;
      case 9 of 1: s := s + 'x'; else s := s + '-else'; end;
      if (i = 2) and not (j = 2) then s := s + '-ok' else s := s + '-nein';
      Result := s + '|' + IntToStr(n) + '|' + IntToStr(Inner(1)) + '|' + IntToStr(Twice(K));
    end;";
    assert_eq!(
        eval_fn(src).unwrap(),
        Value::str("321-eins-else-ok|20|21|6")
    );
}

#[test]
fn exit_and_finally() {
    let src = "
    function Execute: Variant;
    var i: Integer;
    begin
      Result := 'a';
      try
        for i := 1 to 10 do
          if i = 3 then exit;
        Result := 'nie';
      finally
        Result := Result + IntToStr(i);
      end;
      Result := 'nie';
    end;";
    assert_eq!(eval_fn(src).unwrap(), Value::str("a3"));
    // Laufzeitfehler: finally läuft, der Aufruf bricht ab
    let src = "
    procedure Execute(var S: Integer);
    begin
      try
        S := 1;
        // BUG-139: nil-Zugriffe sind kein Fehler mehr; echter Laufzeitfehler
        S := S div 0;
        S := 2;
      finally
        S := S + 10;
      end;
    end;";
    let p = program(src);
    let mut h = TestHost::default();
    let slot = Rc::new(RefCell::new(Value::Int(0)));
    let e = run(
        &p,
        &mut h,
        Value::Nil,
        "Execute",
        vec![EntryArg::Ref(slot.clone())],
        1,
        Limits::default(),
    )
    .unwrap_err();
    assert!(e.message.contains("Division durch 0"), "{e}");
    assert_eq!(*slot.borrow(), Value::Int(11));
}

#[test]
fn step_limit_aborts_endless_loop() {
    let p = program("procedure Execute; begin while True do begin end; end;");
    let mut h = TestHost::default();
    let limits = Limits {
        max_steps: 10_000,
        max_depth: 50,
    };
    let e = run(&p, &mut h, Value::Nil, "Execute", vec![], 1, limits).unwrap_err();
    assert!(e.message.contains("Schrittgrenze"), "{e}");
    let p = program("procedure Execute; begin Execute; end;");
    let e = run(&p, &mut h, Value::Nil, "Execute", vec![], 1, limits).unwrap_err();
    assert!(e.message.contains("Aufruftiefe"), "{e}");
}

/// BUG-139 (`skin-kompatibilitaet.md` §4 [UNBESTÄTIGT], ersetzt für diesen Fall
/// `skin-script-runtime.md` „Laufzeitfehler“): `Set`/Methoden an nil tun nichts, `Get` liefert
/// nil, das Skript läuft weiter (Charm `pwbSeparator`, M5 `coverart` …); vermerkt nur im
/// Protokoll (stderr mit `JAMPLAYER_DEBUG`).
#[test]
fn testfall2_findobject_nil() {
    let p = program(
        "procedure Execute(Sender, Arguments: TComponent);
         var v: Variant;
         begin
           if FindObject('gibtsnicht') = nil then OutputDebugString('nil');
           FindObject('gibtsnicht').Set('Visible', False);
           v := FindObject('gibtsnicht').Get('Visible');
           FindObject('gibtsnicht').Execute;
           if v = nil then OutputDebugString('Get nil');
           OutputDebugString('weiter');
         end;",
    );
    let mut h = TestHost::default();
    let args = vec![EntryArg::Value(Value::Nil), EntryArg::Value(Value::Nil)];
    run(
        &p,
        &mut h,
        Value::Nil,
        "Execute",
        args,
        1,
        Limits::default(),
    )
    .expect("läuft weiter");
    let own: Vec<&str> = h
        .log
        .iter()
        .map(String::as_str)
        .filter(|l| !l.contains("übergangen"))
        .collect();
    assert_eq!(own, vec!["nil", "Get nil", "weiter"]);
    assert_eq!(
        h.log.iter().filter(|l| l.contains("übergangen")).count(),
        3,
        "Set, Get, Execute an nil im Protokoll: {:?}",
        h.log
    );
    // der nächste Aufruf läuft normal
    let p = program("procedure Execute; begin FindObject('lbl').Set('Template', 'x'); end;");
    run(
        &p,
        &mut h,
        Value::Nil,
        "Execute",
        vec![],
        1,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(
        h.props.get(&("lbl".into(), "template".into())),
        Some(&Value::str("x"))
    );
}

#[test]
fn testfall3_event_arguments() {
    let p = program(
        "procedure Execute(Sender, Arguments: TComponent);
         begin
           if Arguments.Get('Button') = 'mbRight' then
             Sender.Set('Template', Format('%d,%d', Arguments.Get('X'), Arguments.Get('Y')));
         end;",
    );
    let mut h = TestHost::default();
    let sender = Value::Obj(Obj::Host(HostRef {
        kind: HostKind::Element,
        name: "lbl".into(),
    }));
    let args = args_object(vec![
        ("X".into(), Value::Int(5)),
        ("Y".into(), Value::Int(7)),
        ("Button".into(), Value::str("mbRight")),
    ]);
    run(
        &p,
        &mut h,
        Value::Nil,
        "Execute",
        vec![EntryArg::Value(sender), EntryArg::Value(args)],
        1,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(
        h.props.get(&("lbl".into(), "template".into())),
        Some(&Value::str("5,7"))
    );
}

#[test]
fn testfall4_visualization_sum() {
    let p = program(
        "procedure Execute(Data: TVisualizationData);
         var i: Integer; s: Double;
         begin
           s := 0;
           for i := 0 to 255 do s := s + Data.Spectrum[0, i];
           OutputDebugString(FloatToStr(s) + ' ' + FloatToStr(Data.Waveform[1, 511]));
         end;",
    );
    let mut d = VisData::default();
    d.spectrum[0] = (0..256).map(|i| f64::from(i) / 256.0).collect();
    d.waveform[1] = vec![-0.5; 512];
    let mut h = TestHost::default();
    run(
        &p,
        &mut h,
        Value::Nil,
        "Execute",
        vec![EntryArg::Value(Value::Obj(Obj::Vis(Rc::new(d))))],
        1,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(h.log, vec!["127.5 -0.5"]);
}

#[test]
fn testfall5_bindings_get_data() {
    assert_eq!(
        eval_fn("function Execute: Variant; begin Result := BindingsGetDataAsText2('prvTest', 'Value', 'Value * 2'); end;").unwrap(),
        Value::str("42")
    );
    assert_eq!(
        eval_fn("function Execute: Variant; begin Result := BindingsGetDataAsInteger('prvTest', 'Value') + 1; end;").unwrap(),
        Value::Int(22)
    );
    assert_eq!(
        eval_fn("function Execute: Variant; begin Result := BindingsGetDataAsBoolean3('prvTest', 'Value', '', ''); end;").unwrap(),
        Value::Bool(true)
    );
    // dieselbe Folge mit einem freistehenden Satz (runtime §4.1)
    let src = "function Execute: Variant;
      var B: TASEBindings; L: TASEBindingLink;
      begin
        B := TASEBindings.Create;
        try
          L := B.LinkAdd('In');
          L.Set('Source', 'prvTest');
          L.Set('SourcePin', 'Value');
          L.Set('Expression', 'Value * 2');
          Result := B.GetDataAsInteger('In');
          if B.LinkFind('Fehlt') <> nil then Result := -1;
        finally
          B.Free;
        end;
      end;";
    assert_eq!(eval_fn(src).unwrap(), Value::Int(42));
}

#[test]
fn self_config_cast_and_resources() {
    let p = program(
        "procedure Execute(EventData: TComponent);
         var n: Integer;
         begin
           n := ConfigGet('Zaehler', 5);
           ConfigSet('Zaehler', n + 1);
           Self.Set('Template', EventData.Get('Name') + ':' + IntToStr(Integer(ConfigGet('Zaehler', 0))));
           with FindObject('acPlay') do Execute;
           BeginUpdateResources;
           FindResource('Skin.Color.Main').Set('ID', 'Skin.Color.Other');
           EndUpdateResources;
         end;",
    );
    let mut h = TestHost::default();
    let owner = Value::Obj(Obj::Host(HostRef {
        kind: HostKind::Provider,
        name: "lbl".into(),
    }));
    let form = Value::Obj(Obj::Host(HostRef {
        kind: HostKind::Form,
        name: "MainForm".into(),
    }));
    run(
        &p,
        &mut h,
        owner,
        "Execute",
        vec![EntryArg::Value(form)],
        1,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(h.config.get("Zaehler"), Some(&Value::Int(6)));
    assert_eq!(
        h.props.get(&("lbl".into(), "template".into())),
        Some(&Value::str("MainForm:6"))
    );
    assert_eq!(h.calls, vec!["acPlay.Execute"]);
    assert_eq!(
        h.props.get(&("Skin.Color.Main".into(), "id".into())),
        Some(&Value::str("Skin.Color.Other"))
    );
}

#[test]
fn fsxml_roundtrip_of_test_scripts() {
    use jam_skin_format::script::{read_fsxml, write_fsxml};
    let src = "procedure Execute(var State: Integer);
      begin while State > 0 do repeat State := State - 1 until State < 10; end;";
    let bytes = pascal::fsxml(src);
    assert!(bytes.starts_with(b"FSXMLBIN"));
    let node = read_fsxml(&bytes).unwrap();
    assert_eq!(write_fsxml(&node).unwrap(), bytes);
    assert_eq!(node, pascal::compile(src));
}
