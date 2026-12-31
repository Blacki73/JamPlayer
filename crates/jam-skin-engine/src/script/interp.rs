//! Interpreter über dem Syntaxbaum aus `jam_skin_format::script` (`skin-script.md` §2,
//! `skin-script-runtime.md` §1, §5).
//!
//! - Werte dynamisch ([`Value`]), Bezeichner ohne Beachtung der Groß-/Kleinschreibung.
//! - Gültigkeitsbereiche: je Aufruf ein Rahmen; verschachtelte Routinen sehen die Variablen der
//!   umgebenden Routine (statische Kette).
//! - `var`-Parameter teilen sich den Speicherplatz mit der übergebenen Variable.
//! - Laufzeitfehler brechen den Aufruf ab ([`RunError`]); `finally`-Teile laufen trotzdem.
//! - Schrittgrenze gegen Endlosschleifen ([`Limits`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use jam_skin_format::script::{
    BinaryOp, Designator, DesignatorPart, Expr, NumberValue, Pos, Program, Routine, RoutineKind,
    Statement, UnaryOp,
};

use super::builtins;
use super::value::{Obj, Value};
use super::ScriptHost;

/// Speicherplatz einer Variablen (geteilt bei `var`-Parametern).
pub type Slot = Rc<RefCell<Value>>;

/// Laufzeitfehler: bricht den aktuellen Aufruf ab (runtime §5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunError {
    /// Beschreibung.
    pub message: String,
    /// Quellposition, falls bekannt.
    pub pos: Option<Pos>,
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.pos {
            Some(p) => write!(f, "{} (bei {p})", self.message),
            None => f.write_str(&self.message),
        }
    }
}

pub(crate) type R<T> = Result<T, RunError>;

pub(crate) fn fail<T>(msg: impl Into<String>, pos: Option<Pos>) -> R<T> {
    Err(RunError {
        message: msg.into(),
        pos,
    })
}

/// Grenzen eines Aufrufs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Höchstzahl ausgeführter Schritte (Anweisungen, Schleifendurchläufe, Aufrufe).
    pub max_steps: u64,
    /// Höchste Aufruftiefe von Routinen.
    pub max_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_steps: 1_000_000,
            max_depth: 200,
        }
    }
}

/// Argument eines Einstiegsaufrufs: Wert oder Speicherplatz (`var`-Parameter).
#[derive(Debug, Clone)]
pub enum EntryArg {
    /// Wertparameter.
    Value(Value),
    /// Referenzparameter; der Aufrufer liest den Platz danach (oder nicht, runtime §2.1 v0.3).
    Ref(Slot),
}

/// Verknüpfung eines freistehenden Satzes (`TASEBindingLink`, runtime §3.3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Link {
    pub source: String,
    pub source_pin: String,
    pub target_pin: String,
    pub expression: String,
    pub text_format: String,
}

enum Flow {
    Next,
    Exit,
}

struct Frame<'p> {
    vars: HashMap<String, Slot>,
    routine: Option<&'p Routine>,
    static_parent: Option<usize>,
    with: Vec<Value>,
}

/// Typnamen, die als Umwandlung `Typname(x)` ohne Wirkung gelten (runtime §3.1).
const TYPE_NAMES: &[&str] = &[
    "integer",
    "int64",
    "cardinal",
    "byte",
    "word",
    "string",
    "char",
    "double",
    "single",
    "extended",
    "real",
    "boolean",
    "variant",
    "tobject",
    "tcomponent",
    "tasebindings",
    "tasebindinglink",
    "tvisualizationdata",
];

/// Methoden von Objekten, die in `with` vor äußeren Namen gelten.
const MEMBER_NAMES: &[&str] = &[
    "get",
    "set",
    "beginupdate",
    "endupdate",
    "execute",
    "executeaction",
    "linkadd",
    "linkfind",
    "linkdelete",
    "getdataasboolean",
    "getdataasinteger",
    "getdataastext",
    "free",
    "spectrum",
    "waveform",
];

/// Ein laufender Interpreter für ein Programm.
pub struct Interp<'p, 'h> {
    program: &'p Program,
    pub(crate) host: &'h mut dyn ScriptHost,
    frames: Vec<Frame<'p>>,
    consts: HashMap<String, Value>,
    steps: u64,
    limits: Limits,
    /// `Self` (Besitzer des Skripts).
    pub(crate) owner: Value,
    /// Zufallszustand (xorshift64*).
    pub(crate) rng: u64,
    pub(crate) binding_sets: Vec<Vec<Link>>,
}

impl<'p, 'h> Interp<'p, 'h> {
    /// Neuer Interpreter. `seed` macht `Random` reproduzierbar.
    pub fn new(
        program: &'p Program,
        host: &'h mut dyn ScriptHost,
        owner: Value,
        seed: u64,
        limits: Limits,
    ) -> Self {
        Interp {
            program,
            host,
            frames: Vec::new(),
            consts: HashMap::new(),
            steps: 0,
            limits,
            owner,
            rng: seed.max(1),
            binding_sets: Vec::new(),
        }
    }

    /// Ruft die Routine `name` auf oberster Ebene (meist `Execute`) mit `args` auf. Der
    /// Hauptblock des Programms läuft nie (runtime §2.1). Liefert das Ergebnis (`nil` bei
    /// Prozeduren).
    pub fn call_entry(&mut self, name: &str, args: Vec<EntryArg>) -> R<Value> {
        self.init_consts()?;
        let Some(r) = self.program.routine(name) else {
            return fail(format!("Routine „{name}“ fehlt"), None);
        };
        let params = flat_params(r);
        if params.len() != args.len() {
            return fail(
                format!(
                    "„{name}“ erwartet {} Parameter, nicht {}",
                    params.len(),
                    args.len()
                ),
                r.name.pos,
            );
        }
        let mut vars = HashMap::new();
        for ((pname, by_ref, _), a) in params.into_iter().zip(args) {
            let slot = match (by_ref, a) {
                (_, EntryArg::Ref(s)) => s,
                (_, EntryArg::Value(v)) => Rc::new(RefCell::new(v)),
            };
            vars.insert(pname, slot);
        }
        self.run_routine(r, None, vars)
    }

    fn init_consts(&mut self) -> R<()> {
        if !self.consts.is_empty() || self.program.consts.is_empty() {
            return Ok(());
        }
        for c in &self.program.consts {
            let v = self.eval(&c.value)?;
            self.consts.insert(c.name.name.to_ascii_lowercase(), v);
        }
        Ok(())
    }

    fn step(&mut self, pos: Option<Pos>) -> R<()> {
        self.steps += 1;
        if self.steps > self.limits.max_steps {
            return fail(
                format!(
                    "Schrittgrenze ({}) überschritten, Aufruf abgebrochen",
                    self.limits.max_steps
                ),
                pos,
            );
        }
        Ok(())
    }

    fn run_routine(
        &mut self,
        r: &'p Routine,
        static_parent: Option<usize>,
        mut vars: HashMap<String, Slot>,
    ) -> R<Value> {
        if self.frames.len() >= self.limits.max_depth {
            return fail(
                format!("Aufruftiefe über {} (Rekursion?)", self.limits.max_depth),
                r.name.pos,
            );
        }
        self.step(r.name.pos)?;
        for g in &r.locals {
            for n in &g.names {
                vars.insert(
                    n.name.to_ascii_lowercase(),
                    Rc::new(RefCell::new(default_of(&g.type_name))),
                );
            }
        }
        let result = Rc::new(RefCell::new(
            r.result_type.as_deref().map_or(Value::Nil, default_of),
        ));
        if r.kind == RoutineKind::Function {
            vars.insert("result".into(), result.clone());
        }
        self.frames.push(Frame {
            vars,
            routine: Some(r),
            static_parent,
            with: Vec::new(),
        });
        let out = self.exec_block(&r.body);
        self.frames.pop();
        out?;
        let v = result.borrow().clone();
        Ok(v)
    }

    // ------------------------------------------------------------------ Anweisungen

    fn exec_block(&mut self, stmts: &'p [Statement]) -> R<Flow> {
        for s in stmts {
            if let Flow::Exit = self.exec(s)? {
                return Ok(Flow::Exit);
            }
        }
        Ok(Flow::Next)
    }

    fn exec(&mut self, s: &'p Statement) -> R<Flow> {
        self.step(None)?;
        match s {
            Statement::Compound(b) => self.exec_block(b),
            Statement::Assign { target, value } => {
                let v = self.eval(value)?;
                self.assign(target, v)?;
                Ok(Flow::Next)
            }
            Statement::Call(d) => {
                self.eval_designator(d)?;
                Ok(Flow::Next)
            }
            Statement::If {
                cond,
                then_branch,
                else_branch,
            } => {
                if self.cond(cond)? {
                    self.exec(then_branch)
                } else if let Some(e) = else_branch {
                    self.exec(e)
                } else {
                    Ok(Flow::Next)
                }
            }
            Statement::Case {
                selector,
                branches,
                else_branch,
            } => {
                let v = self.eval(selector)?;
                for b in branches {
                    for c in &b.values {
                        let cv = self.eval(c)?;
                        let hit = match cv {
                            Value::Array(items) => items.iter().any(|i| values_equal(&v, i)),
                            other => values_equal(&v, &other),
                        };
                        if hit {
                            return self.exec(&b.body);
                        }
                    }
                }
                match else_branch {
                    Some(e) => self.exec(e),
                    None => Ok(Flow::Next),
                }
            }
            Statement::For {
                var,
                from,
                to,
                body,
                downto,
            } => {
                let a = self.int_of(from)?;
                let b = self.int_of(to)?;
                let slot = self.lookup_var(&var.name).ok_or_else(|| {
                    err(format!("Laufvariable „{}“ unbekannt", var.name), var.pos)
                })?;
                let mut i = a;
                loop {
                    if (!*downto && i > b) || (*downto && i < b) {
                        break;
                    }
                    self.step(var.pos)?;
                    *slot.borrow_mut() = Value::Int(i);
                    if let Flow::Exit = self.exec(body)? {
                        return Ok(Flow::Exit);
                    }
                    i = if *downto { i - 1 } else { i + 1 };
                }
                Ok(Flow::Next)
            }
            Statement::While { cond, body } => {
                while self.cond(cond)? {
                    self.step(None)?;
                    if let Flow::Exit = self.exec(body)? {
                        return Ok(Flow::Exit);
                    }
                }
                Ok(Flow::Next)
            }
            Statement::Repeat { body, until } => loop {
                self.step(None)?;
                if let Flow::Exit = self.exec_block(body)? {
                    return Ok(Flow::Exit);
                }
                if self.cond(until)? {
                    return Ok(Flow::Next);
                }
            },
            Statement::With { object, body } => {
                let o = self.eval_designator(object)?;
                if o.is_nil() {
                    return fail(
                        format!("with: „{}“ ist nil", object.path()),
                        object.parts[0].pos,
                    );
                }
                self.frame_mut().with.push(o);
                let r = self.exec(body);
                self.frame_mut().with.pop();
                r
            }
            Statement::Exit => Ok(Flow::Exit),
            Statement::TryFinally { body, finally } => {
                let r = self.exec_block(body);
                // `finally` läuft immer, auch nach `exit` und Laufzeitfehlern
                let f = self.exec_block(finally)?;
                match (r?, f) {
                    (Flow::Exit, _) | (_, Flow::Exit) => Ok(Flow::Exit),
                    _ => Ok(Flow::Next),
                }
            }
        }
    }

    fn frame_mut(&mut self) -> &mut Frame<'p> {
        if self.frames.is_empty() {
            self.frames.push(Frame {
                vars: HashMap::new(),
                routine: None,
                static_parent: None,
                with: Vec::new(),
            });
        }
        let k = self.frames.len() - 1;
        &mut self.frames[k]
    }

    fn cond(&mut self, e: &'p Expr) -> R<bool> {
        let v = self.eval(e)?;
        v.to_bool().map_err(|m| err(m, expr_pos(e)))
    }

    fn int_of(&mut self, e: &'p Expr) -> R<i64> {
        let v = self.eval(e)?;
        v.to_int().map_err(|m| err(m, expr_pos(e)))
    }

    fn assign(&mut self, target: &'p Designator, v: Value) -> R<()> {
        let (last, head) = target.parts.split_last().expect("Designator nicht leer");
        if head.is_empty() {
            if !last.args.is_empty() {
                return fail(
                    format!("Zuweisung an „{}(…)“ nicht möglich", last.name),
                    last.pos,
                );
            }
            if let Some(slot) = self.lookup_var(&last.name) {
                *slot.borrow_mut() = v;
                return Ok(());
            }
            // Funktionsname als Ergebnis (Pascal)
            if let Some(slot) = self.result_slot_for(&last.name) {
                *slot.borrow_mut() = v;
                return Ok(());
            }
            // Eigenschaft des with-Objekts
            if let Some(o) = self.with_objects().into_iter().next() {
                return self.set_member(&o, &last.name, v, last.pos);
            }
            return fail(format!("unbekannte Variable „{}“", last.name), last.pos);
        }
        let obj = self.eval_parts(head)?;
        self.set_member(&obj, &last.name, v, last.pos)
    }

    /// `Obj.Name := v` bzw. `Obj.Set(Name, v)`.
    fn set_member(&mut self, obj: &Value, name: &str, v: Value, pos: Option<Pos>) -> R<()> {
        match obj {
            Value::Obj(Obj::Host(h)) => {
                let h = h.clone();
                self.host.set(&h, name, &v).map_err(|m| err(m, pos))
            }
            Value::Obj(Obj::Link(s, k)) => builtins::link_set(self, *s, *k, name, &v, pos),
            Value::Obj(Obj::HostLink(h, pin)) => {
                let (h, pin) = (h.clone(), pin.clone());
                self.host
                    .link_set(&h, &pin, name, &v)
                    .map_err(|m| err(m, pos))
            }
            // BUG-139 (`skin-kompatibilitaet.md` §4, ersetzt für diesen Fall
            // `skin-script-runtime.md` „Laufzeitfehler“): Zuweisung an nil tut nichts
            Value::Nil => {
                self.nil_access(name, pos);
                Ok(())
            }
            other => fail(
                format!("{} hat keine Eigenschaft „{name}“", other.type_name()),
                pos,
            ),
        }
    }

    // ------------------------------------------------------------------ Bezeichner

    /// Rahmen der statischen Kette ab dem aktuellen Rahmen.
    fn chain(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut k = self.frames.len().checked_sub(1);
        while let Some(i) = k {
            out.push(i);
            k = self.frames[i].static_parent;
        }
        out
    }

    pub(crate) fn lookup_var(&self, name: &str) -> Option<Slot> {
        let key = name.to_ascii_lowercase();
        self.chain()
            .into_iter()
            .find_map(|i| self.frames[i].vars.get(&key).cloned())
    }

    fn result_slot_for(&self, name: &str) -> Option<Slot> {
        self.chain().into_iter().find_map(|i| {
            let f = &self.frames[i];
            let r = f.routine?;
            (r.kind == RoutineKind::Function && r.name.name.eq_ignore_ascii_case(name))
                .then(|| f.vars.get("result").cloned())
                .flatten()
        })
    }

    fn with_objects(&self) -> Vec<Value> {
        self.chain()
            .into_iter()
            .flat_map(|i| {
                self.frames[i]
                    .with
                    .iter()
                    .rev()
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn find_routine(&self, name: &str) -> Option<(&'p Routine, Option<usize>)> {
        for i in self.chain() {
            if let Some(r) = self.frames[i].routine {
                if let Some(n) = r
                    .nested
                    .iter()
                    .find(|n| n.name.name.eq_ignore_ascii_case(name))
                {
                    return Some((n, Some(i)));
                }
            }
        }
        self.program.routine(name).map(|r| (r, None))
    }

    fn eval_designator(&mut self, d: &'p Designator) -> R<Value> {
        self.eval_parts(&d.parts)
    }

    fn eval_parts(&mut self, parts: &'p [DesignatorPart]) -> R<Value> {
        let mut cur = self.eval_head(&parts[0])?;
        for p in &parts[1..] {
            cur = self.member(cur, p)?;
        }
        Ok(cur)
    }

    fn eval_head(&mut self, p: &'p DesignatorPart) -> R<Value> {
        let name = p.name.to_ascii_lowercase();
        // 1. Variablen und Parameter
        if let Some(slot) = self.lookup_var(&name) {
            let v = slot.borrow().clone();
            if p.args.is_empty() {
                return Ok(v);
            }
            // Zeichen einer Zeichenkette s(i) bzw. indizierter Zugriff
            return self.index(v, p);
        }
        // 2. Konstanten
        if let Some(v) = self.consts.get(&name) {
            return Ok(v.clone());
        }
        match name.as_str() {
            "nil" => return Ok(Value::Nil),
            "true" => return Ok(Value::Bool(true)),
            "false" => return Ok(Value::Bool(false)),
            _ => {}
        }
        // 3. Methoden des with-Objekts
        if MEMBER_NAMES.contains(&name.as_str()) {
            if let Some(o) = self.with_objects().into_iter().next() {
                return self.member(o, p);
            }
        }
        // 4. eigene Routinen
        if let Some((r, parent)) = self.find_routine(&name) {
            return self.call_user(r, parent, &p.args, p.pos);
        }
        // 5. Typumwandlung ohne Wirkung bzw. Typ als Wert
        if TYPE_NAMES.contains(&name.as_str()) {
            return match p.args.as_slice() {
                [] => Ok(Value::Obj(Obj::Type(name))),
                [a] => self.eval(a),
                _ => fail(
                    format!("Umwandlung „{}“ mit mehreren Argumenten", p.name),
                    p.pos,
                ),
            };
        }
        // 6. eingebaute Funktionen
        if let Some(v) = builtins::call(self, &name, &p.args, p.pos)? {
            return Ok(v);
        }
        // 7. Eigenschaft eines with-Objekts
        if let Some(o) = self.with_objects().into_iter().next() {
            return self.member(o, p);
        }
        fail(format!("unbekannter Bezeichner „{}“", p.name), p.pos)
    }

    fn index(&mut self, v: Value, p: &'p DesignatorPart) -> R<Value> {
        let idx = self.eval_args(&p.args)?;
        match (&v, idx.as_slice()) {
            (Value::Str(s), [i]) => {
                let i = i.to_int().map_err(|m| err(m, p.pos))?;
                let c = usize::try_from(i - 1)
                    .ok()
                    .and_then(|k| s.chars().nth(k))
                    .ok_or_else(|| err(format!("Index {i} außerhalb von „{s}“"), p.pos))?;
                Ok(Value::Str(c.to_string()))
            }
            (Value::Array(a), [i]) => {
                let i = i.to_int().map_err(|m| err(m, p.pos))?;
                usize::try_from(i)
                    .ok()
                    .and_then(|k| a.get(k).cloned())
                    .ok_or_else(|| err(format!("Index {i} außerhalb des Felds"), p.pos))
            }
            (Value::Obj(_), _) => self.member(v.clone(), p),
            _ => fail(format!("„{}“ ist nicht indizierbar", p.name), p.pos),
        }
    }

    pub(crate) fn eval_args(&mut self, args: &'p [Expr]) -> R<Vec<Value>> {
        args.iter().map(|a| self.eval(a)).collect()
    }

    /// Speicherplatz einer als Argument übergebenen Variablen (`var`-Parameter).
    pub(crate) fn slot_of(&mut self, e: &Expr) -> R<Slot> {
        if let Expr::Designator(d) = e {
            if let [p] = d.parts.as_slice() {
                if p.args.is_empty() {
                    if let Some(s) = self.lookup_var(&p.name) {
                        return Ok(s);
                    }
                    if let Some(s) = self.result_slot_for(&p.name) {
                        return Ok(s);
                    }
                }
            }
        }
        fail("var-Parameter: Variable erwartet", expr_pos(e))
    }

    fn call_user(
        &mut self,
        r: &'p Routine,
        parent: Option<usize>,
        args: &'p [Expr],
        pos: Option<Pos>,
    ) -> R<Value> {
        let params = flat_params(r);
        if params.len() != args.len() {
            return fail(
                format!(
                    "„{}“ erwartet {} Argument(e), nicht {}",
                    r.name.name,
                    params.len(),
                    args.len()
                ),
                pos,
            );
        }
        let mut vars = HashMap::new();
        for ((pname, by_ref, _), a) in params.into_iter().zip(args) {
            let slot = if by_ref {
                self.slot_of(a)?
            } else {
                Rc::new(RefCell::new(self.eval(a)?))
            };
            vars.insert(pname, slot);
        }
        self.run_routine(r, parent, vars)
    }

    /// BUG-139: Zugriff auf nil übergehen – im Skriptprotokoll vermerkt, auf stderr nur mit
    /// `JAMPLAYER_DEBUG`.
    fn nil_access(&mut self, name: &str, pos: Option<Pos>) {
        let at = pos
            .map(|p| format!(" (bei {}:{})", p.line, p.column))
            .unwrap_or_default();
        let msg = format!("Zugriff auf nil („{name}“) übergangen{at}");
        if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
            eprintln!("Skript: {msg}");
        }
        self.host.log(&msg);
    }

    /// Glied `p` am Wert `cur` (Methode oder Eigenschaft).
    fn member(&mut self, cur: Value, p: &'p DesignatorPart) -> R<Value> {
        let name = p.name.to_ascii_lowercase();
        let pos = p.pos;
        match cur {
            // BUG-139 (`skin-kompatibilitaet.md` §4 [UNBESTÄTIGT], ersetzt für diesen Fall
            // `skin-script-runtime.md` „Laufzeitfehler“): `Set`/Methoden an nil tun nichts,
            // `Get` liefert nil; die Argumente werden ausgewertet, das Skript läuft weiter
            Value::Nil => {
                let _ = self.eval_args(&p.args)?;
                self.nil_access(&p.name, pos);
                Ok(Value::Nil)
            }
            Value::Obj(Obj::Host(h)) => {
                let args = self.eval_args(&p.args)?;
                match (name.as_str(), args.as_slice()) {
                    ("get", [prop]) => self.host.get(&h, &prop.to_text()).map_err(|m| err(m, pos)),
                    ("set", [prop, v]) => {
                        self.host
                            .set(&h, &prop.to_text(), v)
                            .map_err(|m| err(m, pos))?;
                        Ok(Value::Nil)
                    }
                    ("get" | "set", _) => fail(format!("„{}“: falsche Argumentzahl", p.name), pos),
                    // Eigenschaft ohne Klammern, z. B. `Obj.Name`
                    (_, []) if !is_host_method(&name) => {
                        self.host.get(&h, &p.name).map_err(|m| err(m, pos))
                    }
                    _ => self.host.call(&h, &p.name, &args).map_err(|m| err(m, pos)),
                }
            }
            Value::Obj(Obj::Args(list)) => {
                let args = self.eval_args(&p.args)?;
                match (name.as_str(), args.as_slice()) {
                    ("get", [k]) => {
                        let k = k.to_text();
                        Ok(list
                            .borrow()
                            .iter()
                            .find(|(n, _)| n.eq_ignore_ascii_case(&k))
                            .map(|(_, v)| v.clone())
                            .unwrap_or_default())
                    }
                    // BUG-127 (Antwort 558): `Arguments.Set('Handled', True)`
                    ("set", [k, v]) => {
                        let k = k.to_text();
                        let mut l = list.borrow_mut();
                        match l.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&k)) {
                            Some(e) => e.1 = v.clone(),
                            None => l.push((k, v.clone())),
                        }
                        Ok(Value::Nil)
                    }
                    _ => fail(format!("Argumente: unbekannt „{}“", p.name), pos),
                }
            }
            Value::Obj(Obj::Vis(d)) => {
                let args = self.eval_args(&p.args)?;
                let (ch, i) = match args.as_slice() {
                    [c, i] => (
                        c.to_int().map_err(|m| err(m, pos))?,
                        i.to_int().map_err(|m| err(m, pos))?,
                    ),
                    _ => return fail(format!("„{}[Kanal, i]“ erwartet zwei Indizes", p.name), pos),
                };
                let table: &[Vec<f64>] = match name.as_str() {
                    "spectrum" => &d.spectrum,
                    "waveform" => &d.waveform,
                    _ => return fail(format!("Visualisierung: unbekannt „{}“", p.name), pos),
                };
                let v = usize::try_from(ch)
                    .ok()
                    .and_then(|c| table.get(c))
                    .and_then(|row| usize::try_from(i).ok().and_then(|k| row.get(k)))
                    .ok_or_else(|| err(format!("Index [{ch}, {i}] außerhalb"), pos))?;
                Ok(Value::Float(*v))
            }
            Value::Obj(Obj::Type(t)) if name == "create" => {
                if t != "tasebindings" {
                    return fail(format!("„{t}.Create“ nicht unterstützt"), pos);
                }
                self.binding_sets.push(Vec::new());
                Ok(Value::Obj(Obj::Bindings(self.binding_sets.len() - 1)))
            }
            Value::Obj(Obj::Bindings(s)) => {
                let args = self.eval_args(&p.args)?;
                builtins::bindings_method(self, s, &name, &args, pos)
            }
            Value::Obj(Obj::Link(s, k)) => {
                let args = self.eval_args(&p.args)?;
                match (name.as_str(), args.as_slice()) {
                    ("get", [prop]) => builtins::link_get(self, s, k, &prop.to_text(), pos),
                    ("set", [prop, v]) => {
                        builtins::link_set(self, s, k, &prop.to_text(), v, pos)?;
                        Ok(Value::Nil)
                    }
                    ("free", []) => Ok(Value::Nil),
                    _ => fail(format!("Verknüpfung: unbekannt „{}“", p.name), pos),
                }
            }
            Value::Obj(Obj::HostBindings(h)) => {
                let args = self.eval_args(&p.args)?;
                if name == "free" {
                    return Ok(Value::Nil);
                }
                self.host
                    .bindings_call(&h, &p.name, &args)
                    .map_err(|m| err(m, pos))
            }
            Value::Obj(Obj::HostLink(h, pin)) => {
                let args = self.eval_args(&p.args)?;
                match (name.as_str(), args.as_slice()) {
                    ("get", [prop]) => self
                        .host
                        .link_get(&h, &pin, &prop.to_text())
                        .map_err(|m| err(m, pos)),
                    ("set", [prop, v]) => {
                        self.host
                            .link_set(&h, &pin, &prop.to_text(), v)
                            .map_err(|m| err(m, pos))?;
                        Ok(Value::Nil)
                    }
                    ("free", []) => Ok(Value::Nil),
                    (_, []) => self
                        .host
                        .link_get(&h, &pin, &p.name)
                        .map_err(|m| err(m, pos)),
                    _ => fail(format!("Verknüpfung: unbekannt „{}“", p.name), pos),
                }
            }
            other => fail(
                format!("{} hat kein Glied „{}“", other.type_name(), p.name),
                pos,
            ),
        }
    }

    // ------------------------------------------------------------------ Ausdrücke

    /// Wertet einen Ausdruck aus.
    pub fn eval(&mut self, e: &'p Expr) -> R<Value> {
        match e {
            Expr::Number { value, .. } => Ok(match value {
                NumberValue::Int(v) => Value::Int(*v),
                NumberValue::Float(v) => Value::Float(*v),
            }),
            Expr::Str { value, .. } => Ok(Value::Str(value.clone())),
            Expr::Designator(d) => self.eval_designator(d),
            Expr::Unary { op, operand, pos } => {
                let v = self.eval(operand)?;
                unary(*op, v).map_err(|m| err(m, *pos))
            }
            Expr::Binary { op, lhs, rhs, pos } => {
                // ohne Kurzschluss (Pascal-Grundform, skin-script.md §2)
                let a = self.eval(lhs)?;
                let b = self.eval(rhs)?;
                binary(*op, a, b).map_err(|m| err(m, *pos))
            }
        }
    }

    /// Nächste Zufallszahl 0 ≤ x < 1 (xorshift64*).
    pub(crate) fn random(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (r >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn is_host_method(name: &str) -> bool {
    matches!(
        name,
        "beginupdate" | "endupdate" | "execute" | "free" | "dock" | "undock"
    )
}

pub(crate) fn err(msg: impl Into<String>, pos: Option<Pos>) -> RunError {
    RunError {
        message: msg.into(),
        pos,
    }
}

pub(crate) fn expr_pos(e: &Expr) -> Option<Pos> {
    match e {
        Expr::Number { pos, .. } | Expr::Str { pos, .. } => *pos,
        Expr::Designator(d) => d.parts[0].pos,
        Expr::Unary { pos, .. } | Expr::Binary { pos, .. } => *pos,
    }
}

/// Parameter flach: (Name klein, per Referenz, Typ).
fn flat_params(r: &Routine) -> Vec<(String, bool, String)> {
    r.params
        .iter()
        .flat_map(|g| {
            g.group.names.iter().map(move |n| {
                (
                    n.name.to_ascii_lowercase(),
                    g.by_ref,
                    g.group.type_name.clone(),
                )
            })
        })
        .collect()
}

/// Anfangswert einer Variablen nach Typ.
fn default_of(type_name: &str) -> Value {
    match type_name.to_ascii_lowercase().as_str() {
        "integer" | "int64" | "cardinal" | "byte" | "word" => Value::Int(0),
        "double" | "single" | "extended" | "real" | "tdatetime" => Value::Float(0.0),
        "string" | "char" => Value::Str(String::new()),
        "boolean" => Value::Bool(false),
        _ => Value::Nil,
    }
}

fn unary(op: UnaryOp, v: Value) -> Result<Value, String> {
    match (op, v) {
        (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
        (UnaryOp::Not, Value::Int(i)) => Ok(Value::Int(!i)),
        (UnaryOp::Neg, Value::Int(i)) => Ok(Value::Int(i.wrapping_neg())),
        (UnaryOp::Neg, Value::Float(f)) => Ok(Value::Float(-f)),
        (UnaryOp::Plus, v @ (Value::Int(_) | Value::Float(_))) => Ok(v),
        (op, Value::Str(s)) if op != UnaryOp::Not => {
            let v = numeric_of_str(&s).ok_or_else(|| format!("„{s}“ ist keine Zahl"))?;
            unary(op, v)
        }
        (op, v) => Err(format!("{op:?} auf {} nicht möglich", v.type_name())),
    }
}

fn numeric_of_str(s: &str) -> Option<Value> {
    super::value::parse_int(s)
        .map(Value::Int)
        .or_else(|| super::value::parse_float(s).map(Value::Float))
}

fn is_num(v: &Value) -> bool {
    matches!(
        v,
        Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Nil
    )
}

/// Gleichheit für `=` und `case` (Zahlen numerisch, Text genau, `nil` nur mit `nil`).
pub(crate) fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Nil, Value::Nil) => true,
        (Value::Nil, Value::Obj(_)) | (Value::Obj(_), Value::Nil) => false,
        (Value::Obj(x), Value::Obj(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Str(s), n) | (n, Value::Str(s)) if is_num(n) => {
            numeric_of_str(s).is_some_and(|v| num_cmp(&v, n) == Some(std::cmp::Ordering::Equal))
        }
        (x, y) if is_num(x) && is_num(y) => num_cmp(x, y) == Some(std::cmp::Ordering::Equal),
        _ => false,
    }
}

fn num_cmp(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        _ => a.to_float().ok()?.partial_cmp(&b.to_float().ok()?),
    }
}

fn binary(op: BinaryOp, a: Value, b: Value) -> Result<Value, String> {
    use std::cmp::Ordering;
    use BinaryOp::*;
    // Text mit Zahl: Text als Zahl, sonst Verkettung bzw. Textvergleich [UNBESTÄTIGT]
    let (a, b) = match (&a, &b) {
        (Value::Str(s), n) if is_num(n) && !matches!(op, Add) => {
            (numeric_of_str(s).unwrap_or(a.clone()), b)
        }
        (n, Value::Str(s)) if is_num(n) && !matches!(op, Add) => {
            (a, numeric_of_str(s).unwrap_or(b.clone()))
        }
        _ => (a, b),
    };
    match op {
        Eq => return Ok(Value::Bool(values_equal(&a, &b))),
        Ne => return Ok(Value::Bool(!values_equal(&a, &b))),
        Lt | Gt | Le | Ge => {
            let ord = match (&a, &b) {
                (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
                (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
                (x, y) if is_num(x) && is_num(y) => num_cmp(x, y),
                _ => None,
            }
            .ok_or_else(|| format!("Vergleich {} mit {}", a.type_name(), b.type_name()))?;
            let r = match op {
                Lt => ord == Ordering::Less,
                Gt => ord == Ordering::Greater,
                Le => ord != Ordering::Greater,
                _ => ord != Ordering::Less,
            };
            return Ok(Value::Bool(r));
        }
        In => {
            return match &b {
                Value::Array(items) => Ok(Value::Bool(items.iter().any(|i| values_equal(&a, i)))),
                _ => Err("„in“ erwartet eine Menge".into()),
            }
        }
        Is => return Err("„is“ wird nicht unterstützt".into()),
        And | Or | Xor => {
            return match (&a, &b) {
                (Value::Bool(x), Value::Bool(y)) => Ok(Value::Bool(match op {
                    And => *x && *y,
                    Or => *x || *y,
                    _ => x ^ y,
                })),
                (x, y) if is_num(x) && is_num(y) => {
                    let (x, y) = (x.to_int()?, y.to_int()?);
                    Ok(Value::Int(match op {
                        And => x & y,
                        Or => x | y,
                        _ => x ^ y,
                    }))
                }
                _ => Err(format!(
                    "{op:?} mit {} und {}",
                    a.type_name(),
                    b.type_name()
                )),
            }
        }
        _ => {}
    }
    // Verkettung
    if op == Add {
        if let (Value::Str(x), y) | (y, Value::Str(x)) = (&a, &b) {
            let _ = (x, y);
            return match (&a, &b) {
                (Value::Str(x), Value::Str(y)) => Ok(Value::Str(format!("{x}{y}"))),
                (Value::Str(x), n) if is_num(n) => match numeric_of_str(x) {
                    Some(v) => binary(Add, v, b.clone()),
                    None => Ok(Value::Str(format!("{x}{n}"))),
                },
                (n, Value::Str(y)) if is_num(n) => match numeric_of_str(y) {
                    Some(v) => binary(Add, a.clone(), v),
                    None => Ok(Value::Str(format!("{n}{y}"))),
                },
                _ => Err(format!("+ mit {} und {}", a.type_name(), b.type_name())),
            };
        }
    }
    if !(is_num(&a) && is_num(&b)) {
        return Err(format!(
            "{op:?} mit {} und {}",
            a.type_name(),
            b.type_name()
        ));
    }
    let ints = matches!(
        (&a, &b),
        (
            Value::Int(_) | Value::Bool(_) | Value::Nil,
            Value::Int(_) | Value::Bool(_) | Value::Nil
        )
    );
    match op {
        Div => {
            let y = b.to_float()?;
            Ok(Value::Float(a.to_float()? / y))
        }
        IntDiv | Mod => {
            let (x, y) = (a.to_int()?, b.to_int()?);
            if y == 0 {
                return Err("Division durch 0".into());
            }
            Ok(Value::Int(if op == IntDiv {
                x.wrapping_div(y)
            } else {
                x.wrapping_rem(y)
            }))
        }
        Shl | Shr => {
            let (x, y) = (a.to_int()?, b.to_int()?);
            let y = u32::try_from(y.clamp(0, 63)).unwrap_or(0);
            Ok(Value::Int(if op == Shl {
                x.wrapping_shl(y)
            } else {
                ((x as u64) >> y) as i64
            }))
        }
        Add | Sub | Mul if ints => {
            let (x, y) = (a.to_int()?, b.to_int()?);
            Ok(Value::Int(match op {
                Add => x.wrapping_add(y),
                Sub => x.wrapping_sub(y),
                _ => x.wrapping_mul(y),
            }))
        }
        Add | Sub | Mul => {
            let (x, y) = (a.to_float()?, b.to_float()?);
            Ok(Value::Float(match op {
                Add => x + y,
                Sub => x - y,
                _ => x * y,
            }))
        }
        _ => Err(format!("Operator {op:?} nicht unterstützt")),
    }
}
