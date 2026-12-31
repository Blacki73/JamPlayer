//! Werte der Skriptsprache (`skin-script-runtime.md` §1: dynamisch typisiert, `Variant`).

use std::fmt;
use std::rc::Rc;

/// Objekt des Players bzw. Skins, das der [`super::ScriptHost`] verwaltet.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HostRef {
    /// Art.
    pub kind: HostKind,
    /// Name (wie im Skin).
    pub name: String,
}

/// Art eines Host-Objekts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostKind {
    /// Skin-Element (Steuerelement, Container).
    Element,
    /// Provider des Skins.
    Provider,
    /// Formular.
    Form,
    /// Ressource (`FindResource`).
    Resource,
    /// Aktion bzw. eingebaute Quelle des Players (`ac…`, `prv…`).
    Action,
    /// BUG-128: Eigenschaftsgruppe des Schemas (`FindObject('Theme:<Gruppe>')`, z. B.
    /// `Theme:ContextMenu` = Abschnitt `menu`).
    Theme,
}

/// Visualisierungsdaten (`skin-script-runtime.md` §3.4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VisData {
    /// `Spectrum[Kanal, i]`, Kanal 0…2, i 0…255.
    pub spectrum: [Vec<f64>; 3],
    /// `Waveform[Kanal, i]`, Kanal 0…1, i 0…511.
    pub waveform: [Vec<f64>; 2],
}

/// Objektverweis.
#[derive(Debug, Clone, PartialEq)]
pub enum Obj {
    /// Objekt des Hosts.
    Host(HostRef),
    /// Zusatzdaten eines Ereignisses (`Arguments.Get(…)`, BUG-127: auch `Set`, etwa
    /// `Handled`), Namen ohne Beachtung der Groß-/Kleinschreibung.
    Args(Rc<std::cell::RefCell<Vec<(String, Value)>>>),
    /// Visualisierungsdaten.
    Vis(Rc<VisData>),
    /// Freistehender Verknüpfungssatz (`TASEBindings.Create`), Index im Interpreter.
    Bindings(usize),
    /// Verknüpfung (Satz, Index).
    Link(usize, usize),
    /// Typname als Wert (für `TASEBindings.Create`).
    Type(String),
    /// Verknüpfungen eines Host-Objekts (`Obj.Get('Bindings')`, runtime §3.2).
    HostBindings(HostRef),
    /// Verknüpfung eines Host-Objekts: Besitzer und Eingang (`TargetPin`).
    HostLink(HostRef, String),
}

/// Wert (`Variant`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
    /// `nil` bzw. nicht belegt.
    #[default]
    Nil,
    /// Wahrheitswert.
    Bool(bool),
    /// Ganzzahl (64 Bit).
    Int(i64),
    /// Gleitkommazahl.
    Float(f64),
    /// Zeichenkette.
    Str(String),
    /// Feld (Argumente von `Format`).
    Array(Vec<Value>),
    /// Objektverweis.
    Obj(Obj),
}

impl Value {
    /// Zeichenkette.
    pub fn str(s: impl Into<String>) -> Value {
        Value::Str(s.into())
    }

    /// Ist `nil`?
    pub fn is_nil(&self) -> bool {
        matches!(self, Value::Nil)
    }

    /// Typname für Meldungen.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "Boolean",
            Value::Int(_) => "Integer",
            Value::Float(_) => "Double",
            Value::Str(_) => "String",
            Value::Array(_) => "Array",
            Value::Obj(_) => "Objekt",
        }
    }

    /// Als Ganzzahl: Bool 0/1, Gleitkomma gerundet (Variant-Umwandlung), Text als Zahl.
    pub fn to_int(&self) -> Result<i64, String> {
        match self {
            Value::Nil => Ok(0),
            Value::Bool(b) => Ok(i64::from(*b)),
            Value::Int(v) => Ok(*v),
            Value::Float(f) if f.is_finite() => Ok(round_half_even(*f) as i64),
            Value::Str(s) => parse_int(s)
                .or_else(|| parse_float(s).map(|f| round_half_even(f) as i64))
                .ok_or_else(|| format!("„{s}“ ist keine Zahl")),
            other => Err(format!("{} ist keine Zahl", other.type_name())),
        }
    }

    /// Als Gleitkommazahl.
    pub fn to_float(&self) -> Result<f64, String> {
        match self {
            Value::Nil => Ok(0.0),
            Value::Bool(b) => Ok(f64::from(u8::from(*b))),
            Value::Int(v) => Ok(*v as f64),
            Value::Float(f) => Ok(*f),
            Value::Str(s) => parse_float(s).ok_or_else(|| format!("„{s}“ ist keine Zahl")),
            other => Err(format!("{} ist keine Zahl", other.type_name())),
        }
    }

    /// Als Wahrheitswert (Bool; Zahl ≠ 0; Text `True`/`False`).
    pub fn to_bool(&self) -> Result<bool, String> {
        match self {
            Value::Nil => Ok(false),
            Value::Bool(b) => Ok(*b),
            Value::Int(v) => Ok(*v != 0),
            Value::Float(f) => Ok(*f != 0.0),
            Value::Str(s) => str_to_bool(s).ok_or_else(|| format!("„{s}“ ist kein Wahrheitswert")),
            Value::Obj(_) => Ok(true),
            Value::Array(_) => Err("Feld ist kein Wahrheitswert".into()),
        }
    }

    /// Als Text (`VarToStr`): Zahlen wie `IntToStr`/`FloatToStr`, Bool `True`/`False`,
    /// `nil` leer.
    pub fn to_text(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => Ok(()),
            Value::Bool(b) => f.write_str(if *b { "True" } else { "False" }),
            Value::Int(v) => write!(f, "{v}"),
            Value::Float(v) => f.write_str(&float_to_str(*v)),
            Value::Str(s) => f.write_str(s),
            Value::Array(a) => {
                let parts: Vec<String> = a.iter().map(Value::to_string).collect();
                write!(f, "[{}]", parts.join(", "))
            }
            Value::Obj(_) => f.write_str("(Objekt)"),
        }
    }
}

/// Rundet .5 zur geraden Zahl (Delphi `Round`, Banker's Rounding).
pub fn round_half_even(v: f64) -> f64 {
    let r = v.round();
    if (v - v.trunc()).abs() == 0.5 && r % 2.0 != 0.0 {
        r - v.signum()
    } else {
        r
    }
}

/// Ganzzahl dezimal oder hexadezimal mit `$`.
pub fn parse_int(s: &str) -> Option<i64> {
    let t = s.trim();
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let v = match t.strip_prefix('$').or_else(|| t.strip_prefix("0x")) {
        Some(h) => i64::try_from(u64::from_str_radix(h, 16).ok()?).ok()?,
        None => {
            if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            t.parse::<i64>().ok()?
        }
    };
    Some(if neg { -v } else { v })
}

/// Gleitkommazahl mit `.` als Dezimaltrennzeichen (kulturunabhängig, runtime §4.4).
pub fn parse_float(s: &str) -> Option<f64> {
    let t = s.trim();
    if let Some(v) = parse_int(t) {
        return Some(v as f64);
    }
    let ok = !t.is_empty()
        && t.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
    if !ok {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// `StrToBool`: `True`/`False` (Groß-/Kleinschreibung egal) oder eine Zahl (≠ 0 = wahr).
pub fn str_to_bool(s: &str) -> Option<bool> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("true") {
        Some(true)
    } else if t.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        parse_float(t).map(|v| v != 0.0)
    }
}

/// `FloatToStr`: höchstens 15 signifikante Stellen, ohne überflüssige Nullen, `.` als
/// Dezimaltrennzeichen; Exponentialform ab 1E15 bzw. unter 1E-4 (Delphi-Konvention).
pub fn float_to_str(v: f64) -> String {
    if v.is_nan() {
        return "NAN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "INF".into() } else { "-INF".into() };
    }
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-4..1e15).contains(&a) {
        // Exponentialform: Mantisse mit bis zu 15 Stellen, Exponent ohne führende Nullen
        let s = format!("{:.14e}", v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = trim_fraction(m);
        let e: i32 = e.parse().unwrap_or(0);
        let sign = if e < 0 { "-" } else { "" };
        return format!("{m}E{sign}{}", e.abs());
    }
    let digits_before = a.log10().floor() as i32 + 1;
    let decimals = (15 - digits_before).clamp(0, 18) as usize;
    trim_fraction(&format!("{v:.decimals$}")).to_owned()
}

fn trim_fraction(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}
