//! Skripte im Formular (`skin-script-runtime.md` v0.3 §2.1, §3.1, §4.1): Formularskript beim
//! Laden, Skripte von `ScriptableOperatorCounter` je Positionswechsel, `ScriptableEventHandler`
//! über `Execute`, und die Verbindung zum Skin ([`ScriptHost`]).

use std::collections::HashMap;
use std::sync::Arc;

use jam_skin_format::script::{read_program, Program};
use jam_skin_format::xml::Element;
use jam_skin_format::{ResourceKind, Skin};

use super::Form;
use crate::expr::{ExprValue, Expression};
use crate::props;
use crate::providers::{Binding, ProviderState};
use crate::script::{self, EntryArg, HostKind, HostRef, Limits, Value};
use crate::template::{self, TextValue};

/// Höchstzahl der Runden „Skripte ausführen → Bindings neu auswerten“ je Layout.
const MAX_SCRIPT_ROUNDS: usize = 8;
/// Höchste Verschachtelung von Skriptaufrufen (`Execute` eines Handlers aus einem Skript).
const MAX_SCRIPT_NESTING: usize = 8;
/// Startwert für `Random` (reproduzierbar; `Randomize` setzt ihn neu).
const SCRIPT_SEED: u64 = 0x4A41_4D50_4C41_5952;

/// Gespeicherter Konfigurationswert (`ConfigSet`, vorerst nur im Speicher).
#[derive(Debug, Clone, PartialEq)]
enum ConfigValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl ConfigValue {
    fn of(v: &Value) -> ConfigValue {
        match v {
            Value::Bool(b) => ConfigValue::Bool(*b),
            Value::Int(i) => ConfigValue::Int(*i),
            Value::Float(f) => ConfigValue::Float(*f),
            other => ConfigValue::Text(other.to_text()),
        }
    }
    fn value(&self) -> Value {
        match self {
            ConfigValue::Bool(b) => Value::Bool(*b),
            ConfigValue::Int(i) => Value::Int(*i),
            ConfigValue::Float(f) => Value::Float(*f),
            ConfigValue::Text(t) => Value::Str(t.clone()),
        }
    }
}

/// Skriptzustand eines Formulars.
#[derive(Debug, Clone, Default)]
pub(super) struct ScriptState {
    /// Übersetzte Skriptressourcen (Schlüssel: Name ohne Endung, klein); `None` = fehlerhaft.
    programs: HashMap<String, Option<Arc<Program>>>,
    /// Formularskript schon gelaufen.
    started: bool,
    /// Zuletzt gesehene Position je `ScriptableOperatorCounter` (Name klein).
    counter_positions: HashMap<String, i64>,
    /// Protokoll (`OutputDebugString`, Aufrufe, Laufzeitfehler).
    log: Vec<String>,
    /// `ConfigGet`/`ConfigSet` (Übergangslösung: im Speicher).
    config: HashMap<String, ConfigValue>,
    /// Zufallszustand.
    seed: u64,
}

impl ScriptState {
    /// Übersetzt alle Skriptressourcen des Skins; Fehler als Warnung.
    pub(super) fn from_skin(skin: &Skin, warnings: &mut Vec<String>) -> ScriptState {
        let mut programs = HashMap::new();
        for r in skin
            .resources
            .iter()
            .filter(|r| r.kind == ResourceKind::Script)
        {
            let p = match read_program(&r.data) {
                Ok(p) => Some(Arc::new(p)),
                Err(e) => {
                    warnings.push(format!("Skript „{}“ nicht lesbar: {e}", r.name));
                    None
                }
            };
            programs.insert(stem(&r.name), p);
        }
        ScriptState {
            programs,
            seed: SCRIPT_SEED,
            ..ScriptState::default()
        }
    }
}

fn stem(s: &str) -> String {
    jam_skin_format::strip_extension(s).to_ascii_lowercase()
}

fn expr_to_value(v: ExprValue) -> Value {
    match v {
        ExprValue::Int(i) => Value::Int(i),
        ExprValue::Float(f) => Value::Float(f),
        ExprValue::Text(t) => Value::Str(t),
    }
}

/// Eigenschaftswert aus dem Skin als Skriptwert: Ganzzahl, Wahrheitswert oder Text.
fn prop_to_value(s: &str) -> Value {
    let t = s.trim();
    if let Ok(i) = t.parse::<i64>() {
        return Value::Int(i);
    }
    if t.eq_ignore_ascii_case("true") {
        Value::Bool(true)
    } else if t.eq_ignore_ascii_case("false") {
        Value::Bool(false)
    } else {
        Value::str(s)
    }
}

/// Setzt `property name=… value=…` in einer Eigenschaftsliste (ersetzt bzw. hängt an).
fn set_prop(list: &mut Vec<Element>, name: &str, value: &str) {
    match list.iter_mut().find(|p| {
        p.get_attr("name")
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    }) {
        Some(p) => {
            p.attributes.retain(|(k, _)| k != "value");
            p.attributes.push(("value".into(), value.to_owned()));
        }
        None => list.push(
            Element::new("property")
                .attr("name", name)
                .attr("value", value),
        ),
    }
}

impl Form {
    /// Protokoll der Skripte: Aufrufe, `OutputDebugString`, Laufzeitfehler (runtime §5).
    pub fn script_log(&self) -> &[String] {
        &self.scripts.log
    }

    /// Führt die Skripte des Ruhezustands aus (runtime §2.1): beim ersten Mal das
    /// Formularskript, danach die Skripte der `ScriptableOperatorCounter`, deren Position sich
    /// geändert hat. Liefert, ob ein Skript etwas am Formular geändert hat.
    pub(super) fn run_scripts(&mut self) -> bool {
        let mut changed = false;
        for _ in 0..MAX_SCRIPT_ROUNDS {
            let mut round = false;
            if !self.scripts.started {
                self.scripts.started = true;
                if let Some(p) = self.program(&self.name.clone()) {
                    let form = Value::Obj(script::Obj::Host(HostRef {
                        kind: HostKind::Form,
                        name: self.name.clone(),
                    }));
                    let label = format!("Formularskript „{}“", self.name);
                    round |=
                        self.run_program(&p, &label, form.clone(), vec![EntryArg::Value(form)], 0);
                }
            }
            round |= self.run_counter_scripts();
            if !round {
                break;
            }
            changed = true;
            self.refresh_bindings();
        }
        changed
    }

    fn program(&mut self, name: &str) -> Option<Arc<Program>> {
        let key = stem(name);
        match self.scripts.programs.get(&key) {
            Some(Some(p)) => Some(p.clone()),
            Some(None) => None,
            None => None,
        }
    }

    /// Ruft `Execute` auf; Laufzeitfehler werden protokolliert und als Warnung gemeldet.
    /// Liefert, ob das Skript das Formular geändert hat.
    fn run_program(
        &mut self,
        p: &Program,
        label: &str,
        owner: Value,
        args: Vec<EntryArg>,
        nesting: usize,
    ) -> bool {
        self.scripts.log.push(format!("{label}: Execute"));
        let seed = self.scripts.seed;
        let mut host = FormHost {
            form: self,
            dirty: false,
            nesting,
        };
        let r = script::run(
            p,
            &mut host,
            owner,
            "Execute",
            args,
            seed,
            Limits::default(),
        );
        let dirty = host.dirty;
        self.scripts.seed = self
            .scripts
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        if let Err(e) = r {
            let msg = format!("{label}: Laufzeitfehler: {e}");
            self.scripts.log.push(msg.clone());
            if !self.warnings.contains(&msg) {
                self.warnings.push(msg);
            }
        }
        dirty
    }

    /// Skripte der `ScriptableOperatorCounter` mit Binding auf `Position`: Start mit der
    /// Vorgabe, dann 0, dann der Wert der Quelle; jeder Wechsel ein Aufruf, `State` wird nicht
    /// zurückgeschrieben (runtime §2.1 v0.3).
    fn run_counter_scripts(&mut self) -> bool {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        let mut calls = Vec::new();
        for p in self.providers.iter() {
            let (Some(script), ProviderState::Counter { module, position }) = (&p.script, &p.state)
            else {
                continue;
            };
            if !p.is_scriptable() || p.input("Position").is_none() {
                continue;
            }
            let Some(target) = self
                .provider_output(p, "Position", &snapshot, 0)
                .map(|v| v.as_int())
            else {
                continue;
            };
            let key = p.name.to_ascii_lowercase();
            let seq: Vec<i64> = match self.scripts.counter_positions.get(&key) {
                None => {
                    let mut seq = Vec::new();
                    let mut cur = *position;
                    for next in [0, target.rem_euclid(*module)] {
                        if next != cur {
                            seq.push(next);
                            cur = next;
                        }
                    }
                    seq
                }
                Some(&last) if last != target => vec![target],
                Some(_) => vec![],
            };
            calls.push((key, p.name.clone(), script.clone(), target, seq));
        }
        let mut dirty = false;
        for (key, name, script, target, seq) in calls {
            self.scripts.counter_positions.insert(key, target);
            if seq.is_empty() {
                continue;
            }
            let Some(prog) = self.program(&script) else {
                let msg = format!("Skript „{script}“ von „{name}“ fehlt oder ist fehlerhaft");
                if !self.warnings.contains(&msg) {
                    self.warnings.push(msg);
                }
                continue;
            };
            let owner = Value::Obj(script::Obj::Host(HostRef {
                kind: HostKind::Provider,
                name: name.clone(),
            }));
            for state in seq {
                let label = format!("Skript „{script}“ von „{name}“ (State = {state})");
                let slot = std::rc::Rc::new(std::cell::RefCell::new(Value::Int(state)));
                dirty |=
                    self.run_program(&prog, &label, owner.clone(), vec![EntryArg::Ref(slot)], 0);
            }
        }
        dirty
    }

    /// Ruft das Skript eines `ScriptableEventHandler` auf (`Execute`, runtime §2, §3.1) mit
    /// `Sender` und `Arguments` (`nil` = Aufruf aus einem Skript). `Err`, wenn es den Provider
    /// oder sein Skript nicht gibt; Laufzeitfehler des Skripts werden protokolliert.
    pub fn run_event_handler(
        &mut self,
        provider: &str,
        sender: Value,
        arguments: Value,
    ) -> Result<(), String> {
        let changed = self.run_event_handler_nested(provider, sender, arguments, 0)?;
        if changed {
            self.refresh_bindings();
            let _ = self.run_scripts();
        }
        Ok(())
    }

    fn run_event_handler_nested(
        &mut self,
        provider: &str,
        sender: Value,
        arguments: Value,
        nesting: usize,
    ) -> Result<bool, String> {
        if nesting >= MAX_SCRIPT_NESTING {
            return Err(format!("„{provider}“: Skriptaufrufe zu tief verschachtelt"));
        }
        let p = self
            .providers
            .get(provider)
            .ok_or_else(|| format!("Provider „{provider}“ fehlt"))?;
        let name = p.name.clone();
        let script = p
            .script
            .clone()
            .ok_or_else(|| format!("„{name}“ hat kein Skript"))?;
        let prog = self
            .program(&script)
            .ok_or_else(|| format!("Skript „{script}“ fehlt oder ist fehlerhaft"))?;
        let owner = Value::Obj(script::Obj::Host(HostRef {
            kind: HostKind::Provider,
            name: name.clone(),
        }));
        let label = format!("Skript „{script}“ von „{name}“");
        Ok(self.run_program(
            &prog,
            &label,
            owner,
            vec![EntryArg::Value(sender), EntryArg::Value(arguments)],
            nesting + 1,
        ))
    }
}

/// Verbindung des Interpreters zum Formular.
struct FormHost<'a> {
    form: &'a mut Form,
    dirty: bool,
    nesting: usize,
}

impl FormHost<'_> {
    fn note(&mut self, msg: String) {
        self.form.scripts.log.push(msg);
    }

    fn get_element(&self, k: usize, prop: &str) -> Result<Value, String> {
        let n = &self.form.nodes[k];
        let is = |x: &str| prop.eq_ignore_ascii_case(x);
        Ok(if is("Name") {
            Value::str(n.name.clone().unwrap_or_default())
        } else if is("Visible") {
            Value::Bool(n.visible)
        } else if is("Width") {
            Value::Int(i64::from(n.rect.w))
        } else if is("Height") {
            Value::Int(i64::from(n.rect.h))
        } else if is("Left") {
            Value::Int(i64::from(n.rect.x))
        } else if is("Top") {
            Value::Int(i64::from(n.rect.y))
        } else if is("ClassName") {
            Value::str(&n.class)
        } else {
            match props::value(&n.properties, prop) {
                Some(v) => prop_to_value(v),
                None => Value::Nil,
            }
        })
    }

    fn set_element(&mut self, k: usize, prop: &str, v: &Value) -> Result<(), String> {
        let is = |x: &str| prop.eq_ignore_ascii_case(x);
        let n = &mut self.form.nodes[k];
        if is("Visible") {
            let b = v.to_bool()?;
            n.static_visible = b;
            set_prop(
                &mut n.properties,
                "Visible",
                if b { "True" } else { "False" },
            );
        } else if is("Width") || is("Height") {
            let x = i32::try_from(v.to_int()?.clamp(0, 100_000)).unwrap_or(0);
            let w = is("Width");
            // Steuerelement: Größe im PlaceInfo; Hintergrundobjekt: feste Größe über
            // SizeMinimal/SizeMaximal [UNBESTÄTIGT, Rückfrage 77]
            if let Some(pl) = n.place.as_mut() {
                if w {
                    pl.size.0 = x;
                } else {
                    pl.size.1 = x;
                }
            } else if let Some(bg) = n.background.as_mut() {
                let mut min = bg.size_min.unwrap_or((0, 0));
                let mut max = bg.size_max.unwrap_or((0, 0));
                if w {
                    min.0 = x;
                    max.0 = x;
                } else {
                    min.1 = x;
                    max.1 = x;
                }
                bg.size_min = Some(min);
                bg.size_max = Some(max);
            }
            set_prop(&mut n.properties, prop, &x.to_string());
        } else {
            // übrige Eigenschaften (u. a. `Template`, `Caption`) werden beim Zeichnen gelesen
            let text = match v {
                Value::Bool(b) => (if *b { "True" } else { "False" }).to_owned(),
                other => other.to_text(),
            };
            set_prop(&mut n.properties, prop, &text);
        }
        self.dirty = true;
        Ok(())
    }

    fn get_provider(&self, name: &str, prop: &str) -> Result<Value, String> {
        let p = self
            .form
            .providers
            .get(name)
            .ok_or_else(|| format!("Provider „{name}“ fehlt"))?;
        let is = |x: &str| prop.eq_ignore_ascii_case(x);
        if is("Name") {
            return Ok(Value::str(&p.name));
        }
        if is("Expression") {
            return Ok(Value::str(&p.expression_source));
        }
        if is("Script") {
            return Ok(Value::str(p.script.clone().unwrap_or_default()));
        }
        if let (true, ProviderState::Counter { module, .. }) = (is("Module"), &p.state) {
            return Ok(Value::Int(*module));
        }
        let snapshot: Vec<bool> = self.form.nodes.iter().map(|n| n.visible).collect();
        Ok(self
            .form
            .provider_output(p, prop, &snapshot, 0)
            .map(expr_to_value)
            .unwrap_or_default())
    }

    fn set_provider(&mut self, name: &str, prop: &str, v: &Value) -> Result<(), String> {
        let is = |x: &str| prop.eq_ignore_ascii_case(x);
        let p = self
            .form
            .providers
            .get_mut(name)
            .ok_or_else(|| format!("Provider „{name}“ fehlt"))?;
        match &mut p.state {
            ProviderState::Counter { module, position }
                if is("Position") || is("PositionDefault") =>
            {
                // Ein Binding auf `Position` hat Vorrang (Ausgang = Quelle) [UNBESTÄTIGT]
                *position = v.to_int()?.rem_euclid(*module);
            }
            ProviderState::Counter { module, position } if is("Module") => {
                *module = v.to_int()?.max(1);
                *position = position.rem_euclid(*module);
            }
            ProviderState::Commutator if is("Expression") => {
                let src = v.to_text();
                p.expression = match Expression::parse(src.trim()) {
                    Ok(e) => Some(e),
                    Err(e) => {
                        let msg =
                            format!("„{name}“: Ausdruck „{src}“ fehlerhaft ({e}), Ergebnis 0");
                        p.expression_source = src;
                        p.expression = None;
                        self.note(msg);
                        self.dirty = true;
                        return Ok(());
                    }
                };
                p.expression_source = src;
            }
            ProviderState::Concatenator if is("Expression") => p.expression_source = v.to_text(),
            _ => return Err(format!("„{name}“: Eigenschaft „{prop}“ nicht setzbar")),
        }
        self.dirty = true;
        Ok(())
    }

    fn resource_get(&self, id: &str, prop: &str) -> Result<Value, String> {
        let e = self
            .form
            .resources
            .get(id)
            .ok_or_else(|| format!("Ressource „{id}“ fehlt"))?;
        let is = |x: &str| prop.eq_ignore_ascii_case(x);
        if is("Name") {
            return Ok(Value::str(&e.id));
        }
        if is("Color") {
            return Ok(self
                .form
                .resources
                .color(id)
                .map_or(Value::Nil, |c| Value::Int(i64::from(c))));
        }
        let sub = e.resource.children_named("property").find(|c| {
            c.get_attr("name")
                .is_some_and(|n| n.eq_ignore_ascii_case(prop))
        });
        Ok(sub
            .and_then(|s| s.get_attr("value"))
            .map_or(Value::Nil, prop_to_value))
    }

    /// `Set` an einer Ressource: Unterwert des Eintrags setzen, z. B. `ID` (Verweis auf einen
    /// anderen Eintrag, `skin-resources.md` §2) oder `Value`/`Color` (eigene Farbe).
    fn resource_set(&mut self, id: &str, prop: &str, v: &Value) -> Result<(), String> {
        let mut e = self
            .form
            .resources
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Ressource „{id}“ fehlt"))?;
        let (name, text) = if prop.eq_ignore_ascii_case("Color") {
            // eigene Farbe; ein Verweis hätte Vorrang (§3.3) und wird entfernt
            e.resource.children.retain(|c| {
                !c.get_attr("name")
                    .is_some_and(|n| n.eq_ignore_ascii_case("ID"))
            });
            ("Value", (v.to_int()? as u32).to_string())
        } else {
            (prop, v.to_text())
        };
        set_prop(&mut e.resource.children, name, &text);
        self.form.resources.set(e);
        self.dirty = true;
        Ok(())
    }
}

impl script::ScriptHost for FormHost<'_> {
    fn find_object(&mut self, name: &str) -> Option<HostRef> {
        let f = &self.form;
        let kind = if f.providers.get(name).is_some() {
            HostKind::Provider
        } else if f.local_index(name).is_some() {
            HostKind::Element
        } else if f.form_names.iter().any(|x| x.eq_ignore_ascii_case(name))
            || stem(&f.name) == stem(name)
        {
            HostKind::Form
        } else if ["ac", "prv"]
            .iter()
            .any(|p| name.len() > p.len() && name[..p.len()].eq_ignore_ascii_case(p))
        {
            // Aktionen und eingebaute Quellen des Players [UNBESTÄTIGT, Rückfrage 78]
            HostKind::Action
        } else {
            return None;
        };
        Some(HostRef {
            kind,
            name: name.to_owned(),
        })
    }

    fn find_resource(&mut self, name: &str) -> Option<HostRef> {
        self.form.resources.get(name).map(|e| HostRef {
            kind: HostKind::Resource,
            name: e.id.clone(),
        })
    }

    fn get(&mut self, obj: &HostRef, prop: &str) -> Result<Value, String> {
        match obj.kind {
            HostKind::Element => {
                let k = self
                    .form
                    .local_index(&obj.name)
                    .ok_or_else(|| format!("Objekt „{}“ fehlt", obj.name))?;
                self.get_element(k, prop)
            }
            HostKind::Provider => self.get_provider(&obj.name, prop),
            HostKind::Resource => self.resource_get(&obj.name, prop),
            HostKind::Form => {
                if prop.eq_ignore_ascii_case("Name") {
                    return Ok(Value::str(&obj.name));
                }
                let own = stem(&self.form.name) == stem(&obj.name);
                if own
                    && (prop.eq_ignore_ascii_case("Width") || prop.eq_ignore_ascii_case("Height"))
                {
                    let r = self.form.nodes[0].rect;
                    let v = if prop.eq_ignore_ascii_case("Width") {
                        r.w
                    } else {
                        r.h
                    };
                    return Ok(Value::Int(i64::from(v)));
                }
                Ok(self
                    .form
                    .pin_value(&obj.name, prop)
                    .map(expr_to_value)
                    .unwrap_or_default())
            }
            HostKind::Action => {
                if prop.eq_ignore_ascii_case("Name") {
                    return Ok(Value::str(&obj.name));
                }
                Ok(self
                    .form
                    .pin_value(&obj.name, prop)
                    .map(expr_to_value)
                    .unwrap_or_default())
            }
        }
    }

    fn set(&mut self, obj: &HostRef, prop: &str, value: &Value) -> Result<(), String> {
        match obj.kind {
            HostKind::Element => {
                let k = self
                    .form
                    .local_index(&obj.name)
                    .ok_or_else(|| format!("Objekt „{}“ fehlt", obj.name))?;
                self.set_element(k, prop, value)
            }
            HostKind::Provider => self.set_provider(&obj.name, prop, value),
            HostKind::Resource => self.resource_set(&obj.name, prop, value),
            HostKind::Form | HostKind::Action => {
                // Formulareigenschaften (`Restriction`, `RegisterInMenu`, `Docked` …):
                // protokollieren und ignorieren (Teil 1)
                self.note(format!(
                    "{}.Set('{prop}', {}) ignoriert",
                    obj.name,
                    value.to_text()
                ));
                Ok(())
            }
        }
    }

    fn call(&mut self, obj: &HostRef, method: &str, _args: &[Value]) -> Result<Value, String> {
        let m = method.to_ascii_lowercase();
        match (obj.kind, m.as_str()) {
            (_, "beginupdate" | "endupdate" | "free") => Ok(Value::Nil),
            (HostKind::Provider, "execute") => {
                let is_handler = self
                    .form
                    .providers
                    .get(&obj.name)
                    .is_some_and(|p| p.class.eq_ignore_ascii_case("ScriptableEventHandler"));
                if !is_handler {
                    return Err(format!("„{}“ ist kein ScriptableEventHandler", obj.name));
                }
                let nesting = self.nesting;
                let changed = self.form.run_event_handler_nested(
                    &obj.name,
                    Value::Nil,
                    Value::Nil,
                    nesting,
                )?;
                self.dirty |= changed;
                Ok(Value::Nil)
            }
            (HostKind::Action, "execute") => {
                self.note(format!("Aktion „{}“ ausgeführt (ohne Wirkung)", obj.name));
                Ok(Value::Nil)
            }
            (HostKind::Form, "dock" | "undock") => {
                self.note(format!("{}.{method} ignoriert", obj.name));
                Ok(Value::Nil)
            }
            _ => Err(format!("„{}“ hat keine Methode „{method}“", obj.name)),
        }
    }

    fn binding_value(
        &mut self,
        source: &str,
        pin: &str,
        expression: &str,
        text_format: &str,
    ) -> Result<Value, String> {
        let v = self
            .form
            .pin_value(source, pin)
            .ok_or_else(|| format!("Quelle „{source}.{pin}“ nicht angeboten"))?;
        let v = if expression.trim().is_empty() {
            v
        } else {
            let b = Binding {
                source: source.to_owned(),
                source_pin: pin.to_owned(),
                target_pin: String::new(),
                expression: Some(
                    Expression::parse(expression.trim())
                        .map_err(|e| format!("Ausdruck „{expression}“: {e}"))?,
                ),
            };
            b.apply(v)
        };
        if text_format.is_empty() {
            return Ok(expr_to_value(v));
        }
        let tv = match v {
            ExprValue::Int(i) => TextValue::Number(i),
            other => TextValue::Text(other.to_string()),
        };
        Ok(Value::Str(template::render(text_format, &tv)))
    }

    fn begin_update_resources(&mut self) {
        self.form.resources.begin_update();
    }

    fn end_update_resources(&mut self) {
        self.form.resources.end_update();
        self.dirty = true;
    }

    fn config_get(&mut self, key: &str) -> Option<Value> {
        self.form.scripts.config.get(key).map(ConfigValue::value)
    }

    fn config_set(&mut self, key: &str, value: Value) {
        self.form
            .scripts
            .config
            .insert(key.to_owned(), ConfigValue::of(&value));
    }

    fn log(&mut self, message: &str) {
        self.note(message.to_owned());
    }
}
