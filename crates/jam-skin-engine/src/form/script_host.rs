//! Skripte im Formular (`skin-script-runtime.md` v0.3 §2.1, §3.1, §4.1): Formularskript beim
//! Laden, Skripte von `ScriptableOperatorCounter` je Positionswechsel, `ScriptableEventHandler`
//! über `Execute`, und die Verbindung zum Skin ([`ScriptHost`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use jam_skin_format::script::{read_program, Program};
use jam_skin_format::xml::Element;
use jam_skin_format::{ResourceKind, Skin};

use super::script_config::{skin_config_path, ConfigStore};
use super::Form;
use crate::expr::{ExprValue, Expression};
use crate::props;
use crate::providers::{Binding, ProviderState};
use crate::script::{self, args_object, EntryArg, HostKind, HostRef, Limits, Obj, Value, VisData};
use crate::template::{self, TextValue};

/// Höchstzahl der Runden „Skripte ausführen → Bindings neu auswerten“ je Layout.
const MAX_SCRIPT_ROUNDS: usize = 8;
/// Höchste Verschachtelung von Skriptaufrufen (`Execute` eines Handlers aus einem Skript).
const MAX_SCRIPT_NESTING: usize = 8;
/// Startwert für `Random` (reproduzierbar; `Randomize` setzt ihn neu).
const SCRIPT_SEED: u64 = 0x4A41_4D50_4C41_5952;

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
    /// `ConfigGet`/`ConfigSet` (Datei je Skin, runtime offene Punkte Nr. 5).
    config: ConfigStore,
    /// Zufallszustand.
    seed: u64,
    /// Schon gemeldete Laufzeitfehler (Skript und Fehlertext; T6: je Skript und Fehlerort
    /// einmal).
    reported: std::collections::HashSet<String>,
    /// Neue Laufzeitfehler seit [`Form::take_script_errors`].
    new_errors: Vec<String>,
}

impl ScriptState {
    /// Übersetzte Skripte des Skins und Warnungen (H5b: einmal je Ladevorgang, alle
    /// Formulare teilen die Programme).
    pub(super) fn compile(skin: &Skin) -> (HashMap<String, Option<Arc<Program>>>, Vec<String>) {
        let mut warnings = Vec::new();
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
        (programs, warnings)
    }

    /// Zustand mit schon übersetzten Programmen.
    pub(super) fn with_programs(
        skin: &Skin,
        programs: HashMap<String, Option<Arc<Program>>>,
    ) -> ScriptState {
        // Datei je Skin; ohne Skinnamen (z. B. Testskins) nur im Speicher
        let path = skin.info.as_ref().and_then(|i| {
            skin_config_path(
                &i.name,
                std::env::var_os("XDG_CONFIG_HOME").as_deref(),
                std::env::var_os("HOME").as_deref(),
            )
        });
        ScriptState {
            programs,
            seed: SCRIPT_SEED,
            config: ConfigStore::with_path(path),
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

    /// Eintrag im Skriptprotokoll.
    pub(super) fn scripts_log(&mut self, msg: String) {
        self.scripts.log.push(msg);
    }

    /// Datei für `ConfigGet`/`ConfigSet` setzen (`None` = nur im Speicher). Vorgabe beim Laden:
    /// [`crate::skin_config_path`] mit dem Namen des Skins, ohne Namen nur im Speicher.
    /// Bereits gelesene Werte werden verworfen.
    pub fn set_config_path(&mut self, path: Option<PathBuf>) {
        self.scripts.config = ConfigStore::with_path(path);
    }

    /// Datei für `ConfigGet`/`ConfigSet`, falls gesetzt.
    pub fn config_path(&self) -> Option<&Path> {
        self.scripts.config.path()
    }

    /// Eingabeereignis `event` (z. B. `Click`, `MouseDown`) an Element `element`: Das Skript in
    /// der Eigenschaft `On<event>` läuft mit `Sender` = Element und `Arguments` (`nil` ohne
    /// Argumente). Die Eigenschaft nennt eine Skriptressource oder einen
    /// `ScriptableEventHandler` [UNBESTÄTIGT, Rückfrage 81]. Danach wird neu angeordnet.
    /// Liefert, ob ein Skript lief; `Err`, wenn es das Element oder das genannte Skript nicht
    /// gibt.
    pub fn fire_event(
        &mut self,
        element: &str,
        event: &str,
        arguments: Vec<(String, Value)>,
    ) -> Result<bool, String> {
        let ran = self.run_element_event(element, event, arguments)?;
        if ran {
            self.relayout();
        }
        Ok(ran)
    }

    pub(super) fn run_element_event(
        &mut self,
        element: &str,
        event: &str,
        arguments: Vec<(String, Value)>,
    ) -> Result<bool, String> {
        let args = if arguments.is_empty() {
            Value::Nil
        } else {
            args_object(arguments)
        };
        self.run_element_event_value(element, event, args)
    }

    /// Wie [`Form::run_element_event`] mit fertigem `Arguments`-Objekt (BUG-127: der Aufrufer
    /// liest danach z. B. `Handled`).
    pub(super) fn run_element_event_value(
        &mut self,
        element: &str,
        event: &str,
        args: Value,
    ) -> Result<bool, String> {
        let k = self
            .local_index(element)
            .ok_or_else(|| format!("Element „{element}“ fehlt"))?;
        let n = &self.nodes[k];
        let name = n.name.clone().unwrap_or_default();
        let Some(handler) = props::value(&n.properties, &format!("On{event}"))
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .map(str::to_owned)
        else {
            return Ok(false);
        };
        let sender = Value::Obj(Obj::Host(HostRef {
            kind: HostKind::Element,
            name: name.clone(),
        }));
        if let Some(prog) = self.program(&handler) {
            let label = format!("Skript „{handler}“ ({name}.On{event})");
            self.run_program(
                &prog,
                &label,
                sender.clone(),
                vec![EntryArg::Value(sender), EntryArg::Value(args)],
                0,
            );
            return Ok(true);
        }
        if self
            .providers
            .get(&handler)
            .is_some_and(|p| p.class.eq_ignore_ascii_case("ScriptableEventHandler"))
        {
            self.run_event_handler_nested(&handler, sender, args, 0)?;
            return Ok(true);
        }
        Err(format!("„{name}“.On{event}: Skript „{handler}“ fehlt"))
    }

    /// Klick auf Element `element`: `OnClick`-Skript ([`Form::fire_event`]) und die über
    /// `TargetPin="Action"` gebundene Aktion ([`Form::execute_action`]), falls verfügbar.
    /// Liefert, ob etwas ausgeführt wurde.
    pub fn click(&mut self, element: &str) -> Result<bool, String> {
        let k = self
            .local_index(element)
            .ok_or_else(|| format!("Element „{element}“ fehlt"))?;
        let ran = self.run_element_event(element, "Click", Vec::new())?;
        let action = self.nodes[k]
            .bindings
            .iter()
            .rev()
            .find(|b| b.target_pin.eq_ignore_ascii_case("Action") && !b.source.is_empty())
            .map(|b| b.source.clone());
        let mut acted = false;
        if let Some(a) = action {
            if self.nodes[k].available {
                self.execute_action(&a);
                acted = true;
            }
        }
        if ran || acted {
            self.relayout();
        }
        Ok(ran || acted)
    }

    /// Maustaste gedrückt über Element `element` an (`x`, `y`) relativ zum Element:
    /// `OnMouseDown` mit `Arguments` `X`, `Y`, `Button` (runtime §2.1).
    pub fn mouse_down(
        &mut self,
        element: &str,
        x: i32,
        y: i32,
        button: MouseButton,
    ) -> Result<bool, String> {
        self.fire_event(element, "MouseDown", mouse_args(x, y, button))
    }

    /// Maustaste losgelassen: `OnMouseUp` wie [`Form::mouse_down`].
    pub fn mouse_up(
        &mut self,
        element: &str,
        x: i32,
        y: i32,
        button: MouseButton,
    ) -> Result<bool, String> {
        self.fire_event(element, "MouseUp", mouse_args(x, y, button))
    }

    /// Visualisierungsdaten an alle `ScriptableVisualizationHandler` (runtime §2, §3.4):
    /// `Execute(Data)`. Liefert die Zahl der aufgerufenen Skripte; danach wird neu angeordnet,
    /// falls ein Skript etwas geändert hat.
    pub fn run_visualization(&mut self, data: VisData) -> usize {
        let handlers: Vec<(String, String)> = self
            .providers
            .iter()
            .filter(|p| {
                p.class
                    .eq_ignore_ascii_case("ScriptableVisualizationHandler")
            })
            .filter_map(|p| Some((p.name.clone(), p.script.clone()?)))
            .collect();
        let data = Value::Obj(Obj::Vis(Rc::new(data)));
        let mut count = 0;
        let mut dirty = false;
        for (name, script) in handlers {
            let Some(prog) = self.program(&script) else {
                let msg = format!("Skript „{script}“ von „{name}“ fehlt oder ist fehlerhaft");
                if !self.warnings.contains(&msg) {
                    self.warnings.push(msg);
                }
                continue;
            };
            let owner = Value::Obj(Obj::Host(HostRef {
                kind: HostKind::Provider,
                name: name.clone(),
            }));
            let label = format!("Skript „{script}“ von „{name}“");
            dirty |= self.run_program(&prog, &label, owner, vec![EntryArg::Value(data.clone())], 0);
            count += 1;
        }
        if dirty {
            self.relayout();
        }
        count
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
            update_depth: 0,
            pending: false,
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
        if host.pending {
            // BeginUpdate ohne EndUpdate: Neuberechnung am Ende des Aufrufs
            host.form.recompute();
        }
        self.scripts.seed = self
            .scripts
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        if let Err(e) = r {
            // einmal je Skript und Fehlerort (T6); der Zustand eines Zählers gehört nicht dazu
            let base = label.split(" (State = ").next().unwrap_or(label);
            let msg = format!("{base}: Laufzeitfehler: {e}");
            if self.scripts.reported.insert(msg.clone()) {
                self.scripts.log.push(msg.clone());
                self.scripts.new_errors.push(msg.clone());
                if !self.warnings.contains(&msg) {
                    self.warnings.push(msg);
                }
            }
        }
        dirty
    }

    /// Laufzeitfehler außerhalb eines Skripts (fehlender Handler usw.): wie Skriptfehler
    /// einmal gemeldet.
    pub(super) fn report_runtime(&mut self, msg: String) {
        if self.scripts.reported.insert(msg.clone()) {
            self.scripts.log.push(msg.clone());
            self.scripts.new_errors.push(msg);
        }
    }

    /// Laufzeitfehler der Skripte seit dem letzten Aufruf (dieses und eingebettete Formulare),
    /// je Skript und Fehlerort einmal (T6, runtime §5).
    pub fn take_script_errors(&mut self) -> Vec<String> {
        let mut out = std::mem::take(&mut self.scripts.new_errors);
        for d in &mut self.docked {
            out.extend(d.form.take_script_errors());
        }
        for d in &mut self.undocked {
            out.extend(d.form.take_script_errors());
        }
        out
    }

    /// Skripte der `ScriptableOperatorCounter` mit Binding auf `Position`: Start mit der
    /// Vorgabe, dann 0, dann der Wert der Quelle; jeder Wechsel ein Aufruf, `State` wird nicht
    /// zurückgeschrieben (runtime §2.1 v0.3).
    fn run_counter_scripts(&mut self) -> bool {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        let mut calls = Vec::new();
        for p in self.providers.iter() {
            let (
                Some(script),
                ProviderState::Counter {
                    module, position, ..
                },
            ) = (&p.script, &p.state)
            else {
                continue;
            };
            if !p.is_scriptable() {
                continue;
            }
            let key = p.name.to_ascii_lowercase();
            // BUG-137 (`skin-kompatibilitaet.md` §3): ohne Binding auf `Position` (Charm/M5
            // `ThemeSettingLayout`, gesetzt per Skript oder Bedienung) läuft das Skript bei
            // jeder Änderung der Position und einmal beim Laden mit dem (gespeicherten) Wert
            // [UNBESTÄTIGT, Vorschlag des Spec-Teams]
            if p.input("Position").is_none() {
                let target = *position;
                let seq = match self.scripts.counter_positions.get(&key) {
                    Some(&last) if last == target => vec![],
                    _ => vec![target],
                };
                calls.push((key, p.name.clone(), script.clone(), target, seq));
                continue;
            }
            let Some(target) = self
                .provider_output(p, "Position", &snapshot, 0)
                .map(|v| v.as_int())
            else {
                continue;
            };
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
            self.relayout();
        }
        Ok(())
    }

    pub(super) fn run_event_handler_nested(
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
    /// Das Skript hat etwas geändert.
    dirty: bool,
    nesting: usize,
    /// Tiefe von `BeginUpdate` (runtime §3.1, verschachtelbar).
    update_depth: u32,
    /// Änderung während `BeginUpdate`, Neuberechnung bei `EndUpdate`.
    pending: bool,
}

/// Maustaste (`Arguments.Get('Button')`, runtime §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    /// `mbLeft`
    Left,
    /// `mbRight`
    Right,
    /// `mbMiddle` [UNBESTÄTIGT]
    Middle,
}

impl MouseButton {
    /// Name im Skript.
    pub fn script_name(self) -> &'static str {
        match self {
            MouseButton::Left => "mbLeft",
            MouseButton::Right => "mbRight",
            MouseButton::Middle => "mbMiddle",
        }
    }
}

fn mouse_args(x: i32, y: i32, button: MouseButton) -> Vec<(String, Value)> {
    vec![
        ("X".into(), Value::Int(i64::from(x))),
        ("Y".into(), Value::Int(i64::from(y))),
        ("Button".into(), Value::str(button.script_name())),
    ]
}

/// Setzt ein Attribut (Name ohne Beachtung der Groß-/Kleinschreibung).
fn set_attr(el: &mut Element, name: &str, value: &str) {
    el.attributes.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
    el.attributes.push((name.to_owned(), value.to_owned()));
}

fn get_attr_ci<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attributes
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

/// Name einer Verknüpfungseigenschaft (runtime §3.3) als Attributname.
fn link_attr(prop: &str) -> Result<&'static str, String> {
    [
        "Source",
        "SourcePin",
        "TargetPin",
        "Expression",
        "TextFormat",
    ]
    .into_iter()
    .find(|a| a.eq_ignore_ascii_case(prop))
    .ok_or_else(|| format!("Verknüpfung: unbekannte Eigenschaft „{prop}“"))
}

impl FormHost<'_> {
    fn note(&mut self, msg: String) {
        self.form.scripts.log.push(msg);
    }

    /// Das Skript hat etwas geändert: sofort neu berechnen, innerhalb von
    /// `BeginUpdate`/`EndUpdate` erst am Ende (runtime §3.1).
    fn changed(&mut self) {
        self.dirty = true;
        if self.update_depth == 0 {
            self.form.recompute();
        } else {
            self.pending = true;
        }
    }

    fn element_index(&self, name: &str) -> Result<usize, String> {
        self.form
            .local_index(name)
            .ok_or_else(|| format!("Objekt „{name}“ fehlt"))
    }

    /// Verknüpfungen (`link`) unter der Eigenschaft `Bindings` von Element `k`.
    fn links(&self, k: usize) -> Vec<Element> {
        props::find(&self.form.nodes[k].properties, "Bindings")
            .map(|b| b.children_named("link").cloned().collect())
            .unwrap_or_default()
    }

    /// Ändert die Verknüpfungen von Element `k` und übersetzt sie neu.
    fn edit_links(&mut self, k: usize, f: impl FnOnce(&mut Vec<Element>)) {
        let n = &mut self.form.nodes[k];
        let label = n.name.clone().unwrap_or_else(|| n.class.clone());
        let pos = n.properties.iter().position(|p| {
            p.get_attr("name")
                .is_some_and(|x| x.eq_ignore_ascii_case("Bindings"))
        });
        let pos = pos.unwrap_or_else(|| {
            n.properties
                .push(Element::new("property").attr("name", "Bindings"));
            n.properties.len() - 1
        });
        f(&mut n.properties[pos].children);
        let mut warnings = Vec::new();
        n.bindings = Binding::parse_all(&n.properties, &label, &mut warnings);
        for w in warnings {
            if !self.form.warnings.contains(&w) {
                self.form.warnings.push(w);
            }
        }
        self.changed();
    }

    fn link_pos(links: &[Element], pin: &str) -> Option<usize> {
        links.iter().rposition(|l| {
            l.name == "link"
                && get_attr_ci(l, "TargetPin").is_some_and(|t| t.trim().eq_ignore_ascii_case(pin))
        })
    }

    fn get_element(&self, k: usize, prop: &str) -> Result<Value, String> {
        let n = &self.form.nodes[k];
        let is = |x: &str| prop.eq_ignore_ascii_case(x);
        Ok(if is("Name") {
            Value::str(n.name.clone().unwrap_or_default())
        } else if is("Bindings") {
            Value::Obj(Obj::HostBindings(HostRef {
                kind: HostKind::Element,
                name: n.name.clone().unwrap_or_default(),
            }))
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
        } else if is("Tag") {
            // BUG-137: `Tag` (Vorgabe 0), z. B. `ALayout := Sender.Get('Tag')`
            Value::Int(
                props::value(&n.properties, "Tag")
                    .and_then(props::parse_int)
                    .map_or(0, i64::from),
            )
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
        } else if is("Color") || is("Color.Value") || is("Color.ID") {
            // BUG-129 Rest (K11): Farbe des Elements – `Color.ID` als Verweis ins Verzeichnis,
            // `Color`/`Color.Value` als eigener Wert; danach die Farbe neu lesen
            let text = v.to_text();
            if !n.properties.iter().any(|p| {
                p.get_attr("name")
                    .is_some_and(|x| x.eq_ignore_ascii_case("Color"))
            }) {
                n.properties
                    .push(Element::new("property").attr("name", "Color"));
            }
            let c = n
                .properties
                .iter_mut()
                .find(|p| {
                    p.get_attr("name")
                        .is_some_and(|x| x.eq_ignore_ascii_case("Color"))
                })
                .expect("eben angelegt");
            if is("Color.ID") {
                set_prop(&mut c.children, "ID", &text);
            } else {
                c.attributes.retain(|(k, _)| k != "value");
                c.children.retain(|e| {
                    !e.get_attr("name")
                        .is_some_and(|x| x.eq_ignore_ascii_case("ID"))
                });
                set_prop(&mut c.children, "Value", &text);
            }
            n.color = crate::resources::ColorRef::parse_property(c, &mut Vec::new());
        } else {
            // übrige Eigenschaften (u. a. `Template`, `Caption`) werden beim Zeichnen gelesen
            let text = match v {
                Value::Bool(b) => (if *b { "True" } else { "False" }).to_owned(),
                other => other.to_text(),
            };
            set_prop(&mut n.properties, prop, &text);
        }
        self.changed();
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
        if is("Bindings") {
            // Verknüpfungen von Providern: Teil 3 [UNBESTÄTIGT, Rückfrage 82]
            return Err(format!(
                "„{name}“: Bindings von Providern nicht unterstützt"
            ));
        }
        if let (true, ProviderState::Counter { module, .. }) = (is("Module"), &p.state) {
            return Ok(Value::Int(*module));
        }
        // Timer/Verzögerer (§2.2): `Interval`, `Enabled`
        let timed = matches!(p.state, ProviderState::Timer | ProviderState::Delayer);
        if timed && is("Interval") {
            return Ok(Value::Int(p.interval_ms.map_or(0, |v| v as i64)));
        }
        if timed && is("Enabled") {
            return Ok(Value::Bool(p.enabled));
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
            ProviderState::Counter {
                module, position, ..
            } if is("Position") || is("PositionDefault") => {
                // Ein Binding auf `Position` hat Vorrang (Ausgang = Quelle) [UNBESTÄTIGT]
                *position = v.to_int()?.rem_euclid(*module);
            }
            ProviderState::Counter {
                module, position, ..
            } if is("Module") => {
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
                        self.changed();
                        return Ok(());
                    }
                };
                p.expression_source = src;
            }
            ProviderState::Concatenator if is("Expression") => p.expression_source = v.to_text(),
            ProviderState::Timer | ProviderState::Delayer if is("Interval") => {
                p.interval_ms = Some(u64::try_from(v.to_int()?).unwrap_or(0));
            }
            ProviderState::Timer | ProviderState::Delayer if is("Enabled") => {
                p.enabled = v.to_bool()?;
            }
            _ => return Err(format!("„{name}“: Eigenschaft „{prop}“ nicht setzbar")),
        }
        if is("Enabled") || is("Interval") {
            self.form.restart_timer(name);
        }
        // BUG-137: per Skript gesetzte Zählerstellung (Charm `ThemeClickHandler` im Fenster
        // „Skin Settings“) gilt in allen Formularen und wird je Skin gemerkt
        if is("Position") {
            self.form.note_counter_change(name);
        }
        self.changed();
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
        // BUG-112: auch für die übrigen Formulare des Skins
        self.form.shared.note_resource(e.clone());
        self.form.resources.set(e);
        self.changed();
        Ok(())
    }
}

/// BUG-128 (`skin-kompatibilitaet.md` K5): Gruppe hinter `Theme:<Name>` – `ContextMenu`
/// (bzw. `Menu`) ist der Abschnitt `menu` des Schemas; `None` für andere Gruppen.
fn theme_is_menu(group: &str) -> bool {
    ["ContextMenu", "Menu", "PopupMenu"]
        .iter()
        .any(|g| g.eq_ignore_ascii_case(group.trim()))
}

/// Eigenschaft `path` (`Name`, `Name.Value`, `Name.All`, `Name.Unter`) in der Liste `list`
/// setzen [UNBESTÄTIGT, Rückfrage 558]: `.Value` bzw. ohne Punkt der Wert selbst, `.All` die
/// vier Ränder `Left`/`Top`/`Right`/`Bottom` (und der Wert), sonst die Untereigenschaft.
fn set_path(list: &mut Vec<Element>, path: &str, value: &str) {
    let (name, sub) = match path.split_once('.') {
        Some((n, s)) => (n.trim(), Some(s.trim())),
        None => (path.trim(), None),
    };
    match sub {
        None => set_prop(list, name, value),
        Some(s) if s.eq_ignore_ascii_case("Value") => set_prop(list, name, value),
        Some(s) => {
            if !list.iter().any(|p| {
                p.get_attr("name")
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            }) {
                list.push(Element::new("property").attr("name", name));
            }
            let p = list
                .iter_mut()
                .find(|p| {
                    p.get_attr("name")
                        .is_some_and(|n| n.eq_ignore_ascii_case(name))
                })
                .expect("eben angelegt");
            if s.eq_ignore_ascii_case("All") {
                for side in ["Left", "Top", "Right", "Bottom"] {
                    set_prop(&mut p.children, side, value);
                }
                p.attributes.retain(|(k, _)| k != "value");
                p.attributes.push(("value".into(), value.to_owned()));
            } else {
                set_prop(&mut p.children, s, value);
            }
        }
    }
}

/// Wert der Eigenschaft `path` (wie [`set_path`]) in `list`.
fn get_path(list: &[Element], path: &str) -> Option<String> {
    let (name, sub) = match path.split_once('.') {
        Some((n, s)) => (n.trim(), Some(s.trim())),
        None => (path.trim(), None),
    };
    let p = list.iter().find(|p| {
        p.get_attr("name")
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })?;
    match sub {
        None => p.get_attr("value").map(str::to_owned),
        Some(s) if s.eq_ignore_ascii_case("Value") || s.eq_ignore_ascii_case("All") => {
            p.get_attr("value").map(str::to_owned).or_else(|| {
                p.children
                    .iter()
                    .find(|c| {
                        c.get_attr("name")
                            .is_some_and(|n| n.eq_ignore_ascii_case("Left"))
                    })
                    .and_then(|c| c.get_attr("value"))
                    .map(str::to_owned)
            })
        }
        Some(s) => props::value(&p.children, s).map(str::to_owned),
    }
}

/// BUG-129: eingebettetes bzw. abgelöstes Formular (auch tiefer), das ein Element `name` hat.
fn docked_with_element<'f>(form: &'f mut Form, name: &str) -> Option<&'f mut Form> {
    for d in form.docked.iter_mut().chain(form.undocked.iter_mut()) {
        if d.form.local_index(name).is_some() {
            return Some(&mut d.form);
        }
        if let Some(f) = docked_with_element(&mut d.form, name) {
            return Some(f);
        }
    }
    None
}

impl Form {
    /// BUG-129: Eigenschaft `prop` des Elements `name` (dieses oder ein eingebettetes Formular)
    /// auf `value` setzen, wie `Set` aus einem Skript; `true`, wenn es das Element gab.
    /// BUG-137: Formular-Eigenschaft anwenden, soweit sie dieses Formular betrifft:
    /// `RegisterInMenu` am eigenen Formular, `Visible` an einem hier eingebetteten (Dock-Bereich
    /// zeigen bzw. verbergen). Liefert, ob sich etwas geändert hat.
    pub(super) fn apply_form_write(&mut self, form: &str, prop: &str, value: &str) -> bool {
        let on = props::parse_bool(value).unwrap_or(false);
        if prop.eq_ignore_ascii_case("RegisterInMenu") && stem(&self.name) == stem(form) {
            let text = if on { "True" } else { "False" };
            if self.form_property("RegisterInMenu") == Some(text) {
                return false;
            }
            set_prop(&mut self.form_props, "RegisterInMenu", text);
            return true;
        }
        if prop.eq_ignore_ascii_case("Visible") {
            if let Some(was) = self.set_docked_shown(form, on) {
                return was != on;
            }
        }
        false
    }

    pub(super) fn apply_element_write(&mut self, name: &str, prop: &str, value: &str) -> bool {
        let v = match value {
            "True" => Value::Bool(true),
            "False" => Value::Bool(false),
            other => Value::str(other),
        };
        let form: &mut Form = if self.local_index(name).is_some() {
            self
        } else {
            match docked_with_element(self, name) {
                Some(f) => f,
                None => return false,
            }
        };
        let Some(k) = form.local_index(name) else {
            return false;
        };
        let mut host = FormHost {
            form,
            dirty: false,
            nesting: 0,
            update_depth: 0,
            pending: false,
        };
        host.set_element(k, prop, &v).is_ok()
    }
}

impl FormHost<'_> {
    /// BUG-137 (`skin-kompatibilitaet.md` §3): `Set` an einem Formular-Objekt.
    /// - eigenes Formular `Width`/`Height`: Größenwunsch an den Player (1 = Mindestgröße);
    /// - `Visible`: ein hier eingebettetes Formular zeigt bzw. verbirgt seinen Dock-Bereich,
    ///   sonst öffnet der Player das Fenster;
    /// - `RegisterInMenu`: am eigenen Formular sofort, für alle Fenster über den Player;
    /// - übrige: protokollieren und ignorieren.
    fn set_form(&mut self, name: &str, prop: &str, value: &Value) -> Result<(), String> {
        let is = |x: &str| prop.eq_ignore_ascii_case(x);
        let own = stem(&self.form.name) == stem(name);
        let text = match value {
            Value::Bool(b) => (if *b { "True" } else { "False" }).to_owned(),
            other => other.to_text(),
        };
        if is("Width") || is("Height") {
            let v = u32::try_from(value.to_int()?.max(1)).unwrap_or(1);
            let (w, h) = if is("Width") {
                (Some(v), None)
            } else {
                (None, Some(v))
            };
            if own {
                self.form.request_size(w, h);
            } else {
                // Formular eines anderen Fensters: über den Player
                self.form.shared.note_form(name, prop, &v.to_string());
                self.dirty = true;
            }
            self.note(format!("{name}.Set('{prop}', {v}) (an den Player)"));
            return Ok(());
        }
        if is("Visible") || is("RegisterInMenu") {
            if self.form.apply_form_write(name, prop, &text) {
                self.changed();
            }
            self.form.shared.note_form(name, prop, &text);
            self.dirty = true;
            self.note(format!("{name}.Set('{prop}', {text})"));
            return Ok(());
        }
        if is("Docked") {
            let m = if value.to_bool()? { "Dock" } else { "Undock" };
            return script::ScriptHost::call(
                self,
                &HostRef {
                    kind: HostKind::Form,
                    name: name.to_owned(),
                },
                m,
                &[],
            )
            .map(|_| ());
        }
        self.note(format!("{name}.Set('{prop}', {text}) ignoriert"));
        Ok(())
    }

    /// BUG-129: `Set` an einem Element außerhalb dieses Formulars: eingebettet direkt, sonst
    /// (anderes Fenster) über die geteilten Änderungen.
    fn set_element_elsewhere(
        &mut self,
        name: &str,
        prop: &str,
        value: &Value,
    ) -> Result<(), String> {
        let nesting = self.nesting;
        if let Some(f) = docked_with_element(self.form, name) {
            let k = f.local_index(name).expect("eben gefunden");
            let mut host = FormHost {
                form: f,
                dirty: false,
                nesting,
                update_depth: 0,
                pending: false,
            };
            host.set_element(k, prop, value)?;
            self.changed();
            return Ok(());
        }
        let text = match value {
            Value::Bool(b) => (if *b { "True" } else { "False" }).to_owned(),
            other => other.to_text(),
        };
        self.form.shared.note_element(name, prop, &text);
        self.dirty = true;
        Ok(())
    }

    /// BUG-129: `Get` an einem Element außerhalb dieses Formulars (eingebettet; ein anderes
    /// Fenster liefert nil).
    fn get_element_elsewhere(&mut self, name: &str, prop: &str) -> Result<Value, String> {
        let nesting = self.nesting;
        match docked_with_element(self.form, name) {
            Some(f) => {
                let k = f.local_index(name).expect("eben gefunden");
                let host = FormHost {
                    form: f,
                    dirty: false,
                    nesting,
                    update_depth: 0,
                    pending: false,
                };
                host.get_element(k, prop)
            }
            None if prop.eq_ignore_ascii_case("Name") => Ok(Value::str(name)),
            None => Ok(Value::Nil),
        }
    }
}

impl script::ScriptHost for FormHost<'_> {
    fn apply_skin(&mut self, name: &str) -> bool {
        self.form
            .actions
            .as_ref()
            .is_some_and(|a| a.apply_skin(name))
    }

    fn find_object(&mut self, name: &str) -> Option<HostRef> {
        // BUG-128: `Theme:<Gruppe>` – Eigenschaftsgruppe des Schemas
        if let Some(group) = name
            .get(..6)
            .filter(|p| p.eq_ignore_ascii_case("Theme:"))
            .map(|_| &name[6..])
        {
            return Some(HostRef {
                kind: HostKind::Theme,
                name: group.trim().to_owned(),
            });
        }
        let found_docked = docked_with_element(self.form, name).is_some();
        let f = &self.form;
        // Element vor Provider bei gleichem Namen (runtime v0.4 §2.1); BUG-129: erst das eigene
        // Formular, dann eingebettete, dann die übrigen Formulare des Skins
        let kind = if f.local_index(name).is_some() || found_docked {
            HostKind::Element
        } else if f.providers.get(name).is_some() {
            HostKind::Provider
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
        } else if f
            .foreign_elements
            .contains(&name.trim().to_ascii_lowercase())
        {
            // BUG-129: Element eines anderen Fensters des Skins
            HostKind::Element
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
            HostKind::Element => match self.form.local_index(&obj.name) {
                Some(k) => self.get_element(k, prop),
                None => self.get_element_elsewhere(&obj.name.clone(), prop),
            },
            HostKind::Provider => self.get_provider(&obj.name, prop),
            HostKind::Resource => self.resource_get(&obj.name, prop),
            HostKind::Form => {
                if prop.eq_ignore_ascii_case("Name") {
                    return Ok(Value::str(&obj.name));
                }
                let own = stem(&self.form.name) == stem(&obj.name);
                // BUG-137: `WindowState` des Fensters (Charm: nur bei `wsNormal` verkleinern)
                if prop.eq_ignore_ascii_case("WindowState") {
                    return Ok(Value::str(self.form.window_state));
                }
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
            HostKind::Theme => {
                if prop.eq_ignore_ascii_case("Name") {
                    return Ok(Value::str(&obj.name));
                }
                let v = theme_is_menu(&obj.name)
                    .then(|| {
                        self.form
                            .menu_props
                            .as_deref()
                            .and_then(|l| get_path(l, prop))
                    })
                    .flatten();
                Ok(v.map_or(Value::Nil, |v| match v.trim().parse::<i64>() {
                    Ok(n) => Value::Int(n),
                    Err(_) => Value::Str(v),
                }))
            }
        }
    }

    fn set(&mut self, obj: &HostRef, prop: &str, value: &Value) -> Result<(), String> {
        match obj.kind {
            HostKind::Element => match self.form.local_index(&obj.name) {
                Some(k) => self.set_element(k, prop, value),
                None => self.set_element_elsewhere(&obj.name.clone(), prop, value),
            },
            HostKind::Provider => self.set_provider(&obj.name, prop, value),
            HostKind::Resource => self.resource_set(&obj.name, prop, value),
            HostKind::Form if prop.eq_ignore_ascii_case("Docked") => {
                let m = if value.to_bool()? { "Dock" } else { "Undock" };
                self.call(obj, m, &[]).map(|_| ())
            }
            HostKind::Theme if theme_is_menu(&obj.name) => {
                // BUG-128: Menüstil (`CornerRadius.Value`, `Borders.All` …); wirkt beim
                // nächsten Öffnen eines Menüs (Stil wird je Öffnen aufgelöst)
                let text = value.to_text();
                let list = self.form.menu_props.get_or_insert_with(Vec::new);
                set_path(list, prop, &text);
                self.note(format!("Theme:{}.Set('{prop}', {text})", obj.name));
                Ok(())
            }
            HostKind::Form => self.set_form(&obj.name.clone(), prop, value),
            HostKind::Action | HostKind::Theme => {
                // übrige Eigenschaften: protokollieren und ignorieren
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
            (_, "beginupdate") => {
                self.update_depth += 1;
                Ok(Value::Nil)
            }
            (_, "endupdate") => {
                self.update_depth = self.update_depth.saturating_sub(1);
                if self.update_depth == 0 && std::mem::take(&mut self.pending) {
                    self.form.recompute();
                }
                Ok(Value::Nil)
            }
            (_, "free") => Ok(Value::Nil),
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
                self.form.execute_action(&obj.name);
                Ok(Value::Nil)
            }
            (HostKind::Form, "dock" | "undock") if self.form.actions.is_some() => {
                // BUG-137: mit Player führt er das Ab-/Andocken aus (eigenes Fenster, Größe des
                // Hauptfensters, auch für Formulare anderer Fenster)
                let method = if m == "dock" { "Dock" } else { "Undock" };
                self.form.shared.note_form_call(&obj.name, method);
                self.note(format!("{}.{method} (an den Player)", obj.name));
                self.dirty = true;
                Ok(Value::Nil)
            }
            (HostKind::Form, "dock" | "undock") => {
                // eingebettete Formulare dieses Formulars (§7.12); das Formular selbst kennt
                // seinen Dock-Bereich nicht [UNBESTÄTIGT, Rückfrage 83]
                let done = if m == "dock" {
                    self.form.dock_only(&obj.name)
                } else {
                    self.form.undock_only(&obj.name)
                };
                if done {
                    self.note(format!("{}.{method}", obj.name));
                    self.changed();
                } else {
                    self.note(format!("{}.{method}: ohne Wirkung", obj.name));
                }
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
                text_format: None,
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
        self.changed();
    }

    fn config_get(&mut self, key: &str) -> Option<Value> {
        let s = &mut self.form.scripts;
        s.config.get(key, &mut s.log)
    }

    fn config_set(&mut self, key: &str, value: Value) {
        let s = &mut self.form.scripts;
        s.config.set(key, &value, &mut s.log);
    }

    fn bindings_call(
        &mut self,
        owner: &HostRef,
        method: &str,
        args: &[Value],
    ) -> Result<Value, String> {
        if owner.kind != HostKind::Element {
            return Err(format!("„{}“: Bindings nicht unterstützt", owner.name));
        }
        let k = self.element_index(&owner.name)?;
        let m = method.to_ascii_lowercase();
        let link = |pin: String| Value::Obj(Obj::HostLink(owner.clone(), pin));
        match (m.as_str(), args) {
            ("linkadd", [pin]) => {
                let pin = pin.to_text();
                if Self::link_pos(&self.links(k), &pin).is_none() {
                    let p = pin.clone();
                    self.edit_links(k, |l| l.push(Element::new("link").attr("TargetPin", p)));
                }
                Ok(link(pin))
            }
            ("linkadd", [source, source_pin, pin]) => {
                let pin = pin.to_text();
                let (src, sp, p) = (source.to_text(), source_pin.to_text(), pin.clone());
                self.edit_links(k, move |l| {
                    let i = match Self::link_pos(l, &p) {
                        Some(i) => i,
                        None => {
                            l.push(Element::new("link").attr("TargetPin", p.as_str()));
                            l.len() - 1
                        }
                    };
                    set_attr(&mut l[i], "Source", &src);
                    set_attr(&mut l[i], "SourcePin", &sp);
                });
                Ok(link(pin))
            }
            ("linkfind", [pin]) => {
                let pin = pin.to_text();
                Ok(match Self::link_pos(&self.links(k), &pin) {
                    Some(_) => link(pin),
                    None => Value::Nil,
                })
            }
            ("linkdelete", [pin]) => {
                let pin = pin.to_text();
                if Self::link_pos(&self.links(k), &pin).is_some() {
                    self.edit_links(k, |l| {
                        l.retain(|x| {
                            !(x.name == "link"
                                && get_attr_ci(x, "TargetPin")
                                    .is_some_and(|t| t.trim().eq_ignore_ascii_case(&pin)))
                        })
                    });
                }
                Ok(Value::Nil)
            }
            ("getdataasboolean" | "getdataasinteger" | "getdataastext", [pin]) => {
                let pin = pin.to_text();
                let links = self.links(k);
                let l = Self::link_pos(&links, &pin)
                    .map(|i| links[i].clone())
                    .ok_or_else(|| format!("„{}“: kein Eingang „{pin}“", owner.name))?;
                let a = |n: &str| get_attr_ci(&l, n).unwrap_or_default().trim().to_owned();
                let v = self.binding_value(
                    &a("Source"),
                    &a("SourcePin"),
                    &a("Expression"),
                    &a("TextFormat"),
                )?;
                Ok(match &m["getdataas".len()..] {
                    "boolean" => Value::Bool(v.to_bool()?),
                    "integer" => Value::Int(v.to_int()?),
                    _ => Value::Str(v.to_text()),
                })
            }
            ("executeaction", [pin]) => {
                let pin = pin.to_text();
                let links = self.links(k);
                let source = Self::link_pos(&links, &pin)
                    .and_then(|i| get_attr_ci(&links[i], "Source").map(|s| s.trim().to_owned()))
                    .filter(|s| !s.is_empty());
                match source {
                    Some(s) => {
                        self.form.execute_action(&s);
                    }
                    None => self.note(format!(
                        "„{}“.ExecuteAction(„{pin}“): keine Verknüpfung",
                        owner.name
                    )),
                }
                Ok(Value::Nil)
            }
            _ => Err(format!("TASEBindings: unbekannt „{method}“")),
        }
    }

    fn link_get(&mut self, owner: &HostRef, pin: &str, prop: &str) -> Result<Value, String> {
        let k = self.element_index(&owner.name)?;
        let attr = link_attr(prop)?;
        let links = self.links(k);
        let i = Self::link_pos(&links, pin)
            .ok_or_else(|| format!("„{}“: Verknüpfung „{pin}“ gelöscht", owner.name))?;
        Ok(Value::str(get_attr_ci(&links[i], attr).unwrap_or_default()))
    }

    fn link_set(
        &mut self,
        owner: &HostRef,
        pin: &str,
        prop: &str,
        value: &Value,
    ) -> Result<(), String> {
        let k = self.element_index(&owner.name)?;
        let attr = link_attr(prop)?;
        let i = Self::link_pos(&self.links(k), pin)
            .ok_or_else(|| format!("„{}“: Verknüpfung „{pin}“ gelöscht", owner.name))?;
        let text = value.to_text();
        self.edit_links(k, |l| {
            // `l` enthält nur `link`-Kinder an denselben Stellen wie `links`, falls die
            // Eigenschaft weitere Kinder hat, über die Position unter den `link`-Kindern
            let mut seen = 0;
            for el in l.iter_mut() {
                if el.name == "link" {
                    if seen == i {
                        set_attr(el, attr, &text);
                        break;
                    }
                    seen += 1;
                }
            }
        });
        Ok(())
    }

    fn log(&mut self, message: &str) {
        self.note(message.to_owned());
    }
}
