//! Globale Funktionen der Laufzeit (`skin-script-runtime.md` §4) und die Methoden freistehender
//! Verknüpfungssätze (§3.2, §3.3).

use std::rc::Rc;

use jam_skin_format::script::{Expr, Pos};

use super::fmt;
use super::interp::{err, fail, Interp, Link, R};
use super::value::{float_to_str, parse_float, parse_int, str_to_bool, HostKind, Obj, Value};

/// Ruft die eingebaute Funktion `name` (klein) auf; `None`, wenn es keine gibt.
pub(crate) fn call<'p>(
    it: &mut Interp<'p, '_>,
    name: &str,
    args: &'p [Expr],
    pos: Option<Pos>,
) -> R<Option<Value>> {
    if let Some(v) = call_with_refs(it, name, args, pos)? {
        return Ok(Some(v));
    }
    if !VALUE_FUNCS.contains(&name) {
        return Ok(None);
    }
    let a = it.eval_args(args)?;
    value_func(it, name, &a, pos).map(Some)
}

/// Funktionen mit `var`-Parametern.
fn call_with_refs<'p>(
    it: &mut Interp<'p, '_>,
    name: &str,
    args: &'p [Expr],
    pos: Option<Pos>,
) -> R<Option<Value>> {
    let arity = |n: &[usize]| -> R<()> {
        if n.contains(&args.len()) {
            Ok(())
        } else {
            fail(
                format!("„{name}“: falsche Argumentzahl ({})", args.len()),
                pos,
            )
        }
    };
    let num = |v: R<Value>| -> R<f64> { v?.to_float().map_err(|m| err(m, pos)) };
    let int = |v: &Value| -> R<i64> { v.to_int().map_err(|m| err(m, pos)) };
    match name {
        "inc" | "dec" => {
            arity(&[1, 2])?;
            let slot = it.slot_of(&args[0])?;
            let n = match args.get(1) {
                Some(e) => {
                    let v = it.eval(e)?;
                    int(&v)?
                }
                None => 1,
            };
            let cur = int(&slot.borrow())?;
            *slot.borrow_mut() = Value::Int(if name == "inc" { cur + n } else { cur - n });
            Ok(Some(Value::Nil))
        }
        "setlength" => {
            arity(&[2])?;
            let slot = it.slot_of(&args[0])?;
            let v = it.eval(&args[1])?;
            let n = int(&v)?.max(0) as usize;
            let s = slot.borrow().to_text();
            let mut t: String = s.chars().take(n).collect();
            while t.chars().count() < n {
                t.push(' ');
            }
            *slot.borrow_mut() = Value::Str(t);
            Ok(Some(Value::Nil))
        }
        "delete" => {
            arity(&[3])?;
            let slot = it.slot_of(&args[0])?;
            let from = it.eval(&args[1])?;
            let count = it.eval(&args[2])?;
            let (from, count) = (int(&from)?, int(&count)?);
            let s: Vec<char> = slot.borrow().to_text().chars().collect();
            let out: String = if from < 1 || from as usize > s.len() || count <= 0 {
                s.iter().collect()
            } else {
                let a = from as usize - 1;
                let b = (a + count as usize).min(s.len());
                s[..a].iter().chain(&s[b..]).collect()
            };
            *slot.borrow_mut() = Value::Str(out);
            Ok(Some(Value::Nil))
        }
        "insert" => {
            arity(&[3])?;
            let sub = it.eval(&args[0])?.to_text();
            let slot = it.slot_of(&args[1])?;
            let p = it.eval(&args[2])?;
            let p = int(&p)?;
            let s: Vec<char> = slot.borrow().to_text().chars().collect();
            let k = (p.max(1) as usize - 1).min(s.len());
            let out: String = s[..k]
                .iter()
                .copied()
                .chain(sub.chars())
                .chain(s[k..].iter().copied())
                .collect();
            *slot.borrow_mut() = Value::Str(out);
            Ok(Some(Value::Nil))
        }
        "decodedate" | "decodetime" => {
            let n = if name == "decodedate" { 4 } else { 5 };
            arity(&[n])?;
            let d = num(it.eval(&args[0]))?;
            let parts: Vec<i64> = if name == "decodedate" {
                let (y, m, dd) = fmt::decode_date(d);
                vec![y, m, dd]
            } else {
                let (h, mi, s, ms) = fmt::decode_time(d);
                vec![h, mi, s, ms]
            };
            for (e, v) in args[1..].iter().zip(parts) {
                *it.slot_of(e)?.borrow_mut() = Value::Int(v);
            }
            Ok(Some(Value::Nil))
        }
        "colortoargb" => {
            arity(&[5])?;
            let c = it.eval(&args[0])?;
            let c = int(&c)? as u32;
            for (k, e) in args[1..].iter().enumerate() {
                let shift = 24 - 8 * k as u32;
                *it.slot_of(e)?.borrow_mut() = Value::Int(i64::from((c >> shift) & 0xFF));
            }
            Ok(Some(Value::Nil))
        }
        "colortohsl" | "colortohsla" | "colortohsv" | "colortohsva" => {
            let alpha = name.ends_with('a');
            arity(&[if alpha { 5 } else { 4 }])?;
            let c = it.eval(&args[0])?;
            let c = int(&c)? as u32;
            let (a, r, g, b) = split_argb(c);
            let (x, y, z) = if name.starts_with("colortohsl") {
                rgb_to_hsl(r, g, b)
            } else {
                rgb_to_hsv(r, g, b)
            };
            let mut outs = vec![Value::Float(x), Value::Float(y), Value::Float(z)];
            if alpha {
                outs.push(Value::Int(i64::from(a)));
            }
            for (e, v) in args[1..].iter().zip(outs) {
                *it.slot_of(e)?.borrow_mut() = v;
            }
            Ok(Some(Value::Nil))
        }
        _ => Ok(None),
    }
}

const VALUE_FUNCS: &[&str] = &[
    // §4.1 Skin und Objekte
    "findobject",
    "self",
    "applyskin",
    "outputdebugstring",
    "configget",
    "configset",
    "isfadingenabled",
    "bindingsgetdataasboolean",
    "bindingsgetdataasinteger",
    "bindingsgetdataastext",
    "bindingsgetdataasboolean2",
    "bindingsgetdataasinteger2",
    "bindingsgetdataastext2",
    "bindingsgetdataasboolean3",
    "bindingsgetdataasinteger3",
    "bindingsgetdataastext3",
    // §4.2 Ressourcen
    "findresource",
    "beginupdateresources",
    "endupdateresources",
    "executecolorpicker",
    "executefontpicker",
    // §4.3 Zeichenketten
    "length",
    "copy",
    "pos",
    "uppercase",
    "lowercase",
    "comparetext",
    "chr",
    "ord",
    "trim",
    "trimleft",
    "trimright",
    // §4.4 Umwandlung
    "inttostr",
    "floattostr",
    "booltostr",
    "vartostr",
    "strtoint",
    "strtoint64",
    "strtofloat",
    "strtobool",
    "validint",
    "validfloat",
    "format",
    "formatfloat",
    "formatmasktext",
    "urlescape",
    "inttohex",
    // §4.5 Mathematik
    "abs",
    "round",
    "trunc",
    "int",
    "frac",
    "sqr",
    "sqrt",
    "power",
    "min",
    "max",
    "sin",
    "cos",
    "tan",
    "arctan",
    "exp",
    "ln",
    "log10",
    "pi",
    "randomize",
    "random",
    // §4.6 Datum und Zeit
    "date",
    "time",
    "now",
    "encodedate",
    "encodetime",
    "datetimetostr",
    "datetostr",
    "timetostr",
    "strtodate",
    "strtodatetime",
    "strtotime",
    "formatdatetime",
    "dayofweek",
    "daysinmonth",
    "isleapyear",
    // §4.7 Farben
    "argbtocolor",
    "hsltocolor",
    "hsltocolora",
    "hsvtocolor",
    "hsvtocolora",
    "colortostring",
    "stringtocolor",
];

fn value_func(it: &mut Interp<'_, '_>, name: &str, a: &[Value], pos: Option<Pos>) -> R<Value> {
    let want = |n: &[usize]| -> R<()> {
        if n.contains(&a.len()) {
            Ok(())
        } else {
            fail(format!("„{name}“: falsche Argumentzahl ({})", a.len()), pos)
        }
    };
    let i = |k: usize| -> R<i64> { a[k].to_int().map_err(|m| err(m, pos)) };
    let f = |k: usize| -> R<f64> { a[k].to_float().map_err(|m| err(m, pos)) };
    let s = |k: usize| -> String { a[k].to_text() };
    let float = |v: f64| -> R<Value> {
        if v.is_finite() {
            Ok(Value::Float(v))
        } else {
            fail(format!("„{name}“: ungültiges Ergebnis"), pos)
        }
    };
    Ok(match name {
        // ---------------------------------------------------------------- §4.1
        "findobject" => {
            want(&[1])?;
            match it.host.find_object(&s(0)) {
                Some(h) => Value::Obj(Obj::Host(h)),
                None => Value::Nil,
            }
        }
        "self" => {
            want(&[0])?;
            it.owner.clone()
        }
        "applyskin" => {
            want(&[1])?;
            // BUG-135: an den Player (Suche des Skins, Wechsel nach dem Skript)
            let ok = it.host.apply_skin(&s(0));
            if !ok {
                it.host
                    .log(&format!("ApplySkin(„{}“) nicht ausgeführt", s(0)));
            }
            Value::Bool(ok)
        }
        "outputdebugstring" => {
            want(&[1])?;
            it.host.log(&s(0));
            Value::Nil
        }
        "configget" => {
            want(&[2])?;
            it.host.config_get(&s(0)).unwrap_or_else(|| a[1].clone())
        }
        "configset" => {
            want(&[2])?;
            it.host.config_set(&s(0), a[1].clone());
            Value::Nil
        }
        "isfadingenabled" => {
            want(&[0])?;
            Value::Int(1)
        }
        n if n.starts_with("bindingsgetdataas") => {
            let (kind, extra) = n["bindingsgetdataas".len()..].split_at(
                n["bindingsgetdataas".len()..]
                    .find(|c: char| c.is_ascii_digit())
                    .unwrap_or(n.len() - "bindingsgetdataas".len()),
            );
            let count = match extra {
                "2" => 3,
                "3" => 4,
                _ => 2,
            };
            want(&[count])?;
            let expr = if count >= 3 { s(2) } else { String::new() };
            let tf = if count >= 4 { s(3) } else { String::new() };
            let v = it
                .host
                .binding_value(&s(0), &s(1), &expr, &tf)
                .map_err(|m| err(m, pos))?;
            convert_data(kind, v, pos)?
        }
        // ---------------------------------------------------------------- §4.2
        "findresource" => {
            want(&[1])?;
            match it.host.find_resource(&s(0)) {
                Some(h) => Value::Obj(Obj::Host(h)),
                None => Value::Nil,
            }
        }
        "beginupdateresources" => {
            want(&[0])?;
            it.host.begin_update_resources();
            Value::Nil
        }
        "endupdateresources" => {
            want(&[0])?;
            it.host.end_update_resources();
            Value::Nil
        }
        "executecolorpicker" | "executefontpicker" => {
            want(&[1])?;
            it.host.log(&format!("{name}: kein Dialog im Ruhezustand"));
            Value::Bool(false)
        }
        // ---------------------------------------------------------------- §4.3
        "length" => {
            want(&[1])?;
            match &a[0] {
                Value::Array(v) => Value::Int(v.len() as i64),
                v => Value::Int(v.to_text().chars().count() as i64),
            }
        }
        "copy" => {
            want(&[2, 3])?;
            let chars: Vec<char> = s(0).chars().collect();
            let from = i(1)?.max(1) as usize - 1;
            let count = if a.len() == 3 {
                i(2)?.max(0) as usize
            } else {
                chars.len()
            };
            Value::Str(chars.iter().skip(from).take(count).collect())
        }
        "pos" => {
            want(&[2])?;
            let (sub, hay) = (s(0), s(1));
            Value::Int(match hay.find(&sub) {
                Some(b) if !sub.is_empty() => hay[..b].chars().count() as i64 + 1,
                _ => 0,
            })
        }
        "uppercase" => {
            want(&[1])?;
            Value::Str(s(0).to_uppercase())
        }
        "lowercase" => {
            want(&[1])?;
            Value::Str(s(0).to_lowercase())
        }
        "comparetext" => {
            want(&[2])?;
            let (x, y) = (s(0).to_lowercase(), s(1).to_lowercase());
            Value::Int(match x.cmp(&y) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            })
        }
        "chr" => {
            want(&[1])?;
            let c = u32::try_from(i(0)?)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| err("Chr: ungültiger Code", pos))?;
            Value::Str(c.to_string())
        }
        "ord" => {
            want(&[1])?;
            match &a[0] {
                Value::Bool(b) => Value::Int(i64::from(*b)),
                Value::Int(v) => Value::Int(*v),
                v => Value::Int(
                    v.to_text()
                        .chars()
                        .next()
                        .map_or(0, |c| i64::from(u32::from(c))),
                ),
            }
        }
        "trim" => {
            want(&[1])?;
            Value::Str(s(0).trim().to_owned())
        }
        "trimleft" => {
            want(&[1])?;
            Value::Str(s(0).trim_start().to_owned())
        }
        "trimright" => {
            want(&[1])?;
            Value::Str(s(0).trim_end().to_owned())
        }
        // ---------------------------------------------------------------- §4.4
        "inttostr" => {
            want(&[1])?;
            Value::Str(i(0)?.to_string())
        }
        "floattostr" => {
            want(&[1])?;
            Value::Str(float_to_str(f(0)?))
        }
        "booltostr" => {
            want(&[1, 2])?;
            let b = a[0].to_bool().map_err(|m| err(m, pos))?;
            let use_names = a
                .get(1)
                .map(|v| v.to_bool())
                .transpose()
                .map_err(|m| err(m, pos))?;
            Value::Str(match (b, use_names.unwrap_or(false)) {
                (true, true) => "True".into(),
                (false, true) => "False".into(),
                (true, false) => "-1".into(),
                (false, false) => "0".into(),
            })
        }
        "vartostr" => {
            want(&[1])?;
            Value::Str(s(0))
        }
        "strtoint" | "strtoint64" => {
            want(&[1])?;
            Value::Int(
                parse_int(&s(0))
                    .ok_or_else(|| err(format!("„{}“ ist keine ganze Zahl", s(0)), pos))?,
            )
        }
        "strtofloat" => {
            want(&[1])?;
            Value::Float(
                parse_float(&s(0)).ok_or_else(|| err(format!("„{}“ ist keine Zahl", s(0)), pos))?,
            )
        }
        "strtobool" => {
            want(&[1])?;
            Value::Bool(
                str_to_bool(&s(0))
                    .ok_or_else(|| err(format!("„{}“ ist kein Wahrheitswert", s(0)), pos))?,
            )
        }
        "validint" => {
            want(&[1])?;
            Value::Bool(parse_int(&s(0)).is_some())
        }
        "validfloat" => {
            want(&[1])?;
            Value::Bool(parse_float(&s(0)).is_some())
        }
        "format" => {
            if a.is_empty() {
                return fail("Format: Formatzeile fehlt", pos);
            }
            let args: Vec<Value> = match &a[1..] {
                [Value::Array(v)] => v.clone(),
                rest => rest.to_vec(),
            };
            Value::Str(fmt::format(&s(0), &args).map_err(|m| err(m, pos))?)
        }
        "formatfloat" => {
            want(&[2])?;
            Value::Str(fmt::format_float(&s(0), f(1)?))
        }
        "formatmasktext" => {
            want(&[2])?;
            Value::Str(fmt::format_mask_text(&s(0), &s(1)))
        }
        "urlescape" => {
            want(&[1])?;
            Value::Str(fmt::url_escape(&s(0)))
        }
        "inttohex" => {
            want(&[1, 2])?;
            let w = if a.len() == 2 {
                i(1)?.clamp(0, 16) as usize
            } else {
                0
            };
            Value::Str(format!("{:0w$X}", i(0)?, w = w))
        }
        // ---------------------------------------------------------------- §4.5
        "abs" => {
            want(&[1])?;
            match &a[0] {
                Value::Int(v) => Value::Int(v.wrapping_abs()),
                _ => float(f(0)?.abs())?,
            }
        }
        "round" => {
            want(&[1])?;
            Value::Int(fmt::delphi_round(f(0)?) as i64)
        }
        "trunc" => {
            want(&[1])?;
            Value::Int(f(0)?.trunc() as i64)
        }
        "int" => {
            want(&[1])?;
            float(f(0)?.trunc())?
        }
        "frac" => {
            want(&[1])?;
            float(f(0)?.fract())?
        }
        "sqr" => {
            want(&[1])?;
            match &a[0] {
                Value::Int(v) => Value::Int(v.wrapping_mul(*v)),
                _ => float(f(0)?.powi(2))?,
            }
        }
        "sqrt" => {
            want(&[1])?;
            float(f(0)?.sqrt())?
        }
        "power" => {
            want(&[2])?;
            float(f(0)?.powf(f(1)?))?
        }
        "min" | "max" => {
            want(&[2])?;
            let less = match (&a[0], &a[1]) {
                (Value::Int(x), Value::Int(y)) => x < y,
                _ => f(0)? < f(1)?,
            };
            let first = if name == "min" { less } else { !less };
            if first {
                a[0].clone()
            } else {
                a[1].clone()
            }
        }
        "sin" => {
            want(&[1])?;
            float(f(0)?.sin())?
        }
        "cos" => {
            want(&[1])?;
            float(f(0)?.cos())?
        }
        "tan" => {
            want(&[1])?;
            float(f(0)?.tan())?
        }
        "arctan" => {
            want(&[1])?;
            float(f(0)?.atan())?
        }
        "exp" => {
            want(&[1])?;
            float(f(0)?.exp())?
        }
        "ln" => {
            want(&[1])?;
            float(f(0)?.ln())?
        }
        "log10" => {
            want(&[1])?;
            float(f(0)?.log10())?
        }
        "pi" => {
            want(&[0])?;
            Value::Float(std::f64::consts::PI)
        }
        "randomize" => {
            want(&[0])?;
            let t = fmt::now().to_bits();
            it.rng = t.max(1);
            Value::Nil
        }
        "random" => {
            want(&[0, 1])?;
            let r = it.random();
            if a.len() == 1 {
                // Delphi: Random(N) = ganze Zahl 0 … N − 1
                Value::Int((r * i(0)?.max(0) as f64).floor() as i64)
            } else {
                Value::Float(r)
            }
        }
        // ---------------------------------------------------------------- §4.6
        "date" => {
            want(&[0])?;
            Value::Float(it.host.now().floor())
        }
        "time" => {
            want(&[0])?;
            Value::Float(it.host.now().fract())
        }
        "now" => {
            want(&[0])?;
            Value::Float(it.host.now())
        }
        "encodedate" => {
            want(&[3])?;
            Value::Float(
                fmt::encode_date(i(0)?, i(1)?, i(2)?)
                    .ok_or_else(|| err("EncodeDate: ungültiges Datum", pos))?,
            )
        }
        "encodetime" => {
            want(&[4])?;
            Value::Float(
                fmt::encode_time(i(0)?, i(1)?, i(2)?, i(3)?)
                    .ok_or_else(|| err("EncodeTime: ungültige Zeit", pos))?,
            )
        }
        "datetimetostr" => {
            want(&[1])?;
            Value::Str(fmt::format_date_time("c", f(0)?))
        }
        "datetostr" => {
            want(&[1])?;
            Value::Str(fmt::format_date_time(fmt::DATE_FORMAT, f(0)?))
        }
        "timetostr" => {
            want(&[1])?;
            Value::Str(fmt::format_date_time(fmt::TIME_FORMAT, f(0)?))
        }
        "strtodate" | "strtodatetime" | "strtotime" => {
            want(&[1])?;
            let t = s(0);
            let v = match name {
                "strtodate" => fmt::str_to_date(&t),
                "strtotime" => fmt::str_to_time(&t),
                _ => fmt::str_to_date_time(&t),
            };
            Value::Float(v.ok_or_else(|| err(format!("„{t}“ ist kein gültiges Datum"), pos))?)
        }
        "formatdatetime" => {
            want(&[2])?;
            Value::Str(fmt::format_date_time(&s(0), f(1)?))
        }
        "dayofweek" => {
            want(&[1])?;
            Value::Int(fmt::day_of_week(f(0)?))
        }
        "daysinmonth" => {
            want(&[2])?;
            Value::Int(fmt::days_in_month(i(0)?, i(1)?))
        }
        "isleapyear" => {
            want(&[1])?;
            Value::Bool(fmt::is_leap_year(i(0)?))
        }
        // ---------------------------------------------------------------- §4.7
        "argbtocolor" => {
            want(&[4])?;
            let c = |k: usize| -> R<u32> { Ok(i(k)?.clamp(0, 255) as u32) };
            Value::Int(i64::from(c(0)? << 24 | c(1)? << 16 | c(2)? << 8 | c(3)?))
        }
        "hsltocolor" | "hsltocolora" | "hsvtocolor" | "hsvtocolora" => {
            let alpha = name.ends_with('a');
            want(&[if alpha { 4 } else { 3 }])?;
            let (r, g, b) = if name.starts_with("hsl") {
                hsl_to_rgb(f(0)?, f(1)?, f(2)?)
            } else {
                hsv_to_rgb(f(0)?, f(1)?, f(2)?)
            };
            let al = if alpha {
                i(3)?.clamp(0, 255) as u32
            } else {
                255
            };
            Value::Int(i64::from(
                al << 24 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b),
            ))
        }
        "colortostring" => {
            want(&[1])?;
            Value::Str(format!("{:08X}", i(0)? as u32))
        }
        "stringtocolor" => {
            want(&[1])?;
            let t = s(0);
            let h = t.trim().trim_start_matches('$').trim_start_matches('#');
            Value::Int(i64::from(
                u32::from_str_radix(h, 16)
                    .map_err(|_| err(format!("„{t}“ ist keine Farbe"), pos))?,
            ))
        }
        other => return fail(format!("Funktion „{other}“ nicht umgesetzt"), pos),
    })
}

/// `GetDataAs…`: Wert in die gewünschte Art umwandeln.
fn convert_data(kind: &str, v: Value, pos: Option<Pos>) -> R<Value> {
    Ok(match kind {
        "boolean" => Value::Bool(v.to_bool().map_err(|m| err(m, pos))?),
        "integer" => Value::Int(v.to_int().map_err(|m| err(m, pos))?),
        _ => Value::Str(v.to_text()),
    })
}

/// Methoden eines freistehenden Verknüpfungssatzes (runtime §3.2).
pub(crate) fn bindings_method(
    it: &mut Interp<'_, '_>,
    set: usize,
    name: &str,
    args: &[Value],
    pos: Option<Pos>,
) -> R<Value> {
    let find = |it: &Interp<'_, '_>, pin: &str| {
        it.binding_sets[set]
            .iter()
            .position(|l| l.target_pin.eq_ignore_ascii_case(pin))
    };
    match (name, args) {
        ("linkadd", [pin]) => {
            let pin = pin.to_text();
            let k = match find(it, &pin) {
                Some(k) => k,
                None => {
                    it.binding_sets[set].push(Link {
                        target_pin: pin,
                        ..Link::default()
                    });
                    it.binding_sets[set].len() - 1
                }
            };
            Ok(Value::Obj(Obj::Link(set, k)))
        }
        // zweite Überladung laut Hilfe-Beispielen: Quelle, Quell-Pin, Eingang [UNBESTÄTIGT]
        ("linkadd", [source, source_pin, pin]) => {
            let pin = pin.to_text();
            let k = match find(it, &pin) {
                Some(k) => k,
                None => {
                    it.binding_sets[set].push(Link {
                        target_pin: pin,
                        ..Link::default()
                    });
                    it.binding_sets[set].len() - 1
                }
            };
            let l = &mut it.binding_sets[set][k];
            l.source = source.to_text();
            l.source_pin = source_pin.to_text();
            Ok(Value::Obj(Obj::Link(set, k)))
        }
        ("linkfind", [pin]) => Ok(match find(it, &pin.to_text()) {
            Some(k) => Value::Obj(Obj::Link(set, k)),
            None => Value::Nil,
        }),
        ("linkdelete", [pin]) => {
            if let Some(k) = find(it, &pin.to_text()) {
                // Verweise bleiben gültig: Eintrag leeren statt entfernen
                it.binding_sets[set][k] = Link::default();
            }
            Ok(Value::Nil)
        }
        ("getdataasboolean" | "getdataasinteger" | "getdataastext", [pin]) => {
            let l = find(it, &pin.to_text())
                .map(|k| it.binding_sets[set][k].clone())
                .ok_or_else(|| err(format!("kein Eingang „{}“", pin.to_text()), pos))?;
            let v = it
                .host
                .binding_value(&l.source, &l.source_pin, &l.expression, &l.text_format)
                .map_err(|m| err(m, pos))?;
            convert_data(&name["getdataas".len()..], v, pos)
        }
        ("executeaction", [pin]) => {
            let pin = pin.to_text();
            let l = find(it, &pin).map(|k| it.binding_sets[set][k].clone());
            match l {
                Some(l) if !l.source.is_empty() => {
                    let h = super::value::HostRef {
                        kind: HostKind::Action,
                        name: l.source.clone(),
                    };
                    it.host.call(&h, "Execute", &[]).map_err(|m| err(m, pos))?;
                }
                _ => it
                    .host
                    .log(&format!("ExecuteAction(„{pin}“): keine Verknüpfung")),
            }
            Ok(Value::Nil)
        }
        ("free", []) => Ok(Value::Nil),
        _ => fail(format!("TASEBindings: unbekannt „{name}“"), pos),
    }
}

/// `Link.Get(Name)`.
pub(crate) fn link_get(
    it: &mut Interp<'_, '_>,
    set: usize,
    k: usize,
    prop: &str,
    pos: Option<Pos>,
) -> R<Value> {
    let l = &it.binding_sets[set][k];
    Ok(Value::Str(
        match prop.to_ascii_lowercase().as_str() {
            "source" => &l.source,
            "sourcepin" => &l.source_pin,
            "targetpin" => &l.target_pin,
            "expression" => &l.expression,
            "textformat" => &l.text_format,
            _ => return fail(format!("Verknüpfung: unbekannte Eigenschaft „{prop}“"), pos),
        }
        .clone(),
    ))
}

/// `Link.Set(Name, Wert)`.
pub(crate) fn link_set(
    it: &mut Interp<'_, '_>,
    set: usize,
    k: usize,
    prop: &str,
    v: &Value,
    pos: Option<Pos>,
) -> R<()> {
    let l = &mut it.binding_sets[set][k];
    let slot = match prop.to_ascii_lowercase().as_str() {
        "source" => &mut l.source,
        "sourcepin" => &mut l.source_pin,
        "targetpin" => &mut l.target_pin,
        "expression" => &mut l.expression,
        "textformat" => &mut l.text_format,
        _ => return fail(format!("Verknüpfung: unbekannte Eigenschaft „{prop}“"), pos),
    };
    *slot = v.to_text();
    Ok(())
}

/// Argumente eines Ereignisses als Objekt.
pub fn args_object(list: Vec<(String, Value)>) -> Value {
    Value::Obj(Obj::Args(Rc::new(std::cell::RefCell::new(list))))
}

// ------------------------------------------------------------------------- Farben

fn split_argb(c: u32) -> (u8, u8, u8, u8) {
    ((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// RGB → HSL, jeweils 0.0…1.0.
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    (hue(r, g, b, max, d) / 360.0, s, l)
}

fn hue(r: f64, g: f64, b: f64, max: f64, d: f64) -> f64 {
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h * 60.0
}

/// RGB → HSV: H 0…359, S und V 0.0…1.0 (runtime §4.7).
pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let s = if max == 0.0 { 0.0 } else { d / max };
    let h = if d == 0.0 { 0.0 } else { hue(r, g, b, max, d) };
    (h.rem_euclid(360.0), s, max)
}

fn to_byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// HSL (0.0…1.0) → RGB.
pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    if s <= 0.0 {
        let v = to_byte(l);
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let ch = |t: f64| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (
        to_byte(ch(h + 1.0 / 3.0)),
        to_byte(ch(h)),
        to_byte(ch(h - 1.0 / 3.0)),
    )
}

/// HSV (H 0…359, S/V 0.0…1.0) → RGB.
pub fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    (to_byte(r + m), to_byte(g + m), to_byte(b + m))
}
