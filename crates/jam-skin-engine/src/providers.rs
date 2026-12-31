//! Provider des Skins (`skin/providers`) und Bindings (`skin-data-providers.md` v0.2,
//! `skin-object-model.md` §6).
//!
//! Umgesetzt sind der Zähler `LogicalOperatorCounter` (§9) und die Operator-Provider aus §9.1
//! (v0.12). Die Ausgänge der Operatoren hängen von ihren Eingängen ab (Bindings auf
//! `Value1`…`Value9`, `Switch`, `Position`, `Accessibility`); ausgewertet werden sie in
//! [`crate::Form`], weil die Eingänge beliebige Quellen sein können.

use jam_skin_format::xml::Element;

use crate::expr::{ExprContext, ExprValue, Expression};
use crate::props;

/// Zustand eines Providers des Skins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderState {
    /// `LogicalOperatorCounter` und `ScriptableOperatorCounter`: Zähler mit `module`
    /// Zuständen (§9, §9.1).
    Counter {
        /// `Module` (mindestens 1)
        module: i64,
        /// `Position`
        position: i64,
        /// BUG-118: Zähler mit Binding auf `Position` (`ScriptableOperatorCounter`), dessen
        /// Position die Bedienung geschrieben hat: Wert der Quelle beim Schreiben. Solange die
        /// Quelle diesen Wert behält, gilt `position`; ändert sie sich, wieder die Quelle
        /// [UNBESTÄTIGT, Rückfrage 553].
        held: Option<i64>,
    },
    /// `LogicalOperatorCommutator`: `Expression` über `Value1`…`Value9` → `Result`.
    Commutator,
    /// `LogicalOperatorMultiplexer`: `Value<Switch>` → `Result`.
    Multiplexer,
    /// `LogicalOperatorDelayer`: Ruhewert `Value1` → `Result`.
    Delayer,
    /// `LogicalOperatorTimer`: `Data` = 1, solange `Accessibility` nicht 0 ist.
    Timer,
    /// `StringOperatorConcatenator` und `…Notificator`: Formatzeile → `Result` (Text).
    Concatenator,
    /// Klasse noch nicht umgesetzt.
    Unsupported,
}

/// Ein Provider des Skins.
#[derive(Debug, Clone, PartialEq)]
pub struct SkinProvider {
    /// `name`
    pub name: String,
    /// `class`
    pub class: String,
    /// Zustand
    pub state: ProviderState,
    /// Eingänge (`Bindings`, `TargetPin` = Eingangsname).
    pub inputs: Vec<Binding>,
    /// Eigenschaft `Expression` als Text (Commutator: Ausdruck, Concatenator: Formatzeile).
    pub expression_source: String,
    /// `Expression` übersetzt (nur Commutator).
    pub expression: Option<Expression>,
    /// Name der Skriptressource (`Script`, nur `ScriptableOperatorCounter`).
    pub script: Option<String>,
    /// Liegt in einem Zyklus von Providern (Eingang hängt über Provider von sich selbst ab);
    /// liefert dann keinen Wert.
    pub cyclic: bool,
    /// `Interval` in ms (Timer, Verzögerer; `skin-script-runtime.md` §2.2).
    pub interval_ms: Option<u64>,
    /// `Enabled` (Timer; Vorgabe an).
    pub enabled: bool,
    /// Einträge `<items><item>` (`CustomContextMenu`, Antwort 548).
    pub items: Vec<ProviderItem>,
}

/// Eintrag eines `CustomContextMenu` (`skin-library.md` §3d, Antwort 548).
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderItem {
    /// `name`
    pub name: String,
    /// `Caption` (roh, `@Lng:N;` noch nicht ersetzt)
    pub caption: String,
    /// `RadioItem` = True
    pub radio: bool,
    /// `RadioGroupIndex` (Vorgabe 0)
    pub group: i64,
    /// `Glyph` (Bildname), falls gesetzt
    pub glyph: Option<String>,
    /// `Bindings` (`Action`, `State`, `Accessibility`)
    pub bindings: Vec<Binding>,
}

impl ProviderItem {
    /// Liest die Einträge `items/item` des Providers `p`.
    fn parse_all(p: &Element, label: &str, warnings: &mut Vec<String>) -> Vec<ProviderItem> {
        p.children_named("items")
            .flat_map(|x| x.children_named("item"))
            .map(|it| {
                let ps = props::properties(it);
                let name = it.get_attr("name").unwrap_or_default().to_owned();
                let text = |n: &str| props::value(&ps, n).unwrap_or_default().to_owned();
                let radio = matches!(
                    text("RadioItem").trim().to_ascii_lowercase().as_str(),
                    "true" | "1"
                );
                let glyph = Some(text("Glyph").trim().to_owned()).filter(|g| !g.is_empty());
                ProviderItem {
                    caption: text("Caption"),
                    radio,
                    group: props::value(&ps, "RadioGroupIndex")
                        .and_then(props::parse_int)
                        .map_or(0, i64::from),
                    glyph,
                    bindings: Binding::parse_all(&ps, &format!("{label}.{name}"), warnings),
                    name,
                }
            })
            .collect()
    }
}

impl SkinProvider {
    /// Binding auf den Eingang `name`; das letzte gilt.
    pub fn input(&self, name: &str) -> Option<&Binding> {
        self.inputs
            .iter()
            .rev()
            .find(|b| b.target_pin.eq_ignore_ascii_case(name))
    }

    /// Ist `ScriptableOperatorCounter`?
    pub fn is_scriptable(&self) -> bool {
        self.class.eq_ignore_ascii_case("ScriptableOperatorCounter")
    }
}

/// Alle Provider des Skins.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkinProviders {
    list: Vec<SkinProvider>,
}

impl SkinProviders {
    /// Liest `skin/providers` aus dem Schema. Jeder Provider startet im Anfangszustand.
    pub fn from_schema(schema: &Element, warnings: &mut Vec<String>) -> Self {
        let mut list = Vec::new();
        for p in schema
            .children_named("providers")
            .flat_map(|x| x.children_named("provider"))
        {
            let Some(name) = p.get_attr("name") else {
                warnings.push("Provider ohne Namen ignoriert".into());
                continue;
            };
            let class = p.get_attr("class").unwrap_or_default();
            let ps = props::properties(p);
            let is = |c: &str| class.eq_ignore_ascii_case(c);
            let expression_source = props::value(&ps, "Expression")
                .unwrap_or_default()
                .to_owned();
            let mut expression = None;
            let state = if is("LogicalOperatorCounter") || is("ScriptableOperatorCounter") {
                let int = |n: &str| props::value(&ps, n).and_then(props::parse_int);
                let module = i64::from(int("Module").unwrap_or(1).max(1));
                // Anfangswert = PositionDefault, Vorgabe 0 (§9); außerhalb des Bereichs
                // modulo Module [UNBESTÄTIGT, Rückfrage 40]
                let position = i64::from(int("PositionDefault").unwrap_or(0)).rem_euclid(module);
                ProviderState::Counter {
                    module,
                    position,
                    held: None,
                }
            } else if is("LogicalOperatorCommutator") {
                match Expression::parse(expression_source.trim()) {
                    Ok(e) => expression = Some(e),
                    Err(e) => warnings.push(format!(
                        "Provider „{name}“: Ausdruck „{expression_source}“ fehlerhaft ({e}), Ergebnis 0"
                    )),
                }
                ProviderState::Commutator
            } else if is("LogicalOperatorMultiplexer") {
                ProviderState::Multiplexer
            } else if is("LogicalOperatorDelayer") {
                ProviderState::Delayer
            } else if is("LogicalOperatorTimer") {
                ProviderState::Timer
            } else if is("StringOperatorConcatenator")
                || is("StringOperatorConcatenatorNotificator")
            {
                ProviderState::Concatenator
            } else {
                ProviderState::Unsupported
            };
            let inputs = Binding::parse_all(&ps, name, warnings);
            let interval_ms = props::value(&ps, "Interval")
                .and_then(props::parse_int)
                .map(|v| u64::try_from(v).unwrap_or(0));
            let enabled = props::value(&ps, "Enabled")
                .is_none_or(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false"));
            let script = props::value(&ps, "Script")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let items = ProviderItem::parse_all(p, name, warnings);
            list.push(SkinProvider {
                items,
                name: name.to_owned(),
                class: class.to_owned(),
                state,
                inputs,
                expression_source,
                expression,
                script,
                cyclic: false,
                interval_ms,
                enabled,
            });
        }
        let mut providers = SkinProviders { list };
        providers.mark_cycles(warnings);
        providers
    }

    /// Markiert Provider, die über ihre Eingänge (an andere Provider gebunden) von sich selbst
    /// abhängen, und warnt einmal je Zyklus.
    fn mark_cycles(&mut self, warnings: &mut Vec<String>) {
        let n = self.list.len();
        let index = |name: &str| {
            self.list
                .iter()
                .position(|p| p.name.eq_ignore_ascii_case(name))
        };
        let edges: Vec<Vec<usize>> = self
            .list
            .iter()
            .map(|p| p.inputs.iter().filter_map(|b| index(&b.source)).collect())
            .collect();
        // erreichbar(a, b) per Tiefensuche; n ist klein (Provider eines Skins)
        let reaches = |from: usize, to: usize| {
            let mut seen = vec![false; n];
            let mut stack = edges[from].clone();
            while let Some(k) = stack.pop() {
                if k == to {
                    return true;
                }
                if !std::mem::replace(&mut seen[k], true) {
                    stack.extend(edges[k].iter().copied());
                }
            }
            false
        };
        let cyclic: Vec<bool> = (0..n).map(|k| reaches(k, k)).collect();
        let mut reported = vec![false; n];
        for k in 0..n {
            if !cyclic[k] || reported[k] {
                continue;
            }
            let members: Vec<usize> = (0..n)
                .filter(|&j| cyclic[j] && (j == k || (reaches(k, j) && reaches(j, k))))
                .collect();
            for &j in &members {
                reported[j] = true;
            }
            let names: Vec<&str> = members
                .iter()
                .map(|&j| self.list[j].name.as_str())
                .collect();
            warnings.push(format!(
                "Provider im Zyklus ({}): keine Werte",
                names.join(", ")
            ));
        }
        for (p, c) in self.list.iter_mut().zip(cyclic) {
            p.cyclic = c;
        }
    }

    /// Provider nach Namen (ohne Beachtung der Groß-/Kleinschreibung).
    pub fn get(&self, name: &str) -> Option<&SkinProvider> {
        self.list.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub(crate) fn get_mut(&mut self, name: &str) -> Option<&mut SkinProvider> {
        self.list
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// Alle Provider.
    pub fn iter(&self) -> impl Iterator<Item = &SkinProvider> {
        self.list.iter()
    }

    /// Gespeicherte Position eines Zählers (ohne Binding auf `Position`); `None`, wenn Quelle
    /// oder Pin nicht angeboten werden. Die Ausgänge aller Provider mit ihren Eingängen
    /// liefert [`crate::Form`] über [`SkinProviders::output`].
    pub fn pin_value(&self, source: &str, pin: &str) -> Option<ExprValue> {
        let p = self.get(source)?;
        match p.state {
            ProviderState::Counter { position, .. } if pin.eq_ignore_ascii_case("Position") => {
                Some(ExprValue::Int(position))
            }
            _ => None,
        }
    }

    /// Ausgang eines Operator-Providers aus seinen Eingangswerten (§9.1, Ruhezustand).
    /// `input(name)` liefert den Wert des Eingangs `name` (unbelegt: `Some(0)`), `None`, wenn
    /// die gebundene Quelle nicht angeboten wird. `None` = Pin nicht angeboten.
    pub fn output(
        p: &SkinProvider,
        pin: &str,
        input: &mut dyn FnMut(&str) -> Option<ExprValue>,
    ) -> Option<ExprValue> {
        let is = |n: &str| pin.eq_ignore_ascii_case(n);
        let values = |input: &mut dyn FnMut(&str) -> Option<ExprValue>| {
            (1..=9)
                .map(|k| input(&format!("Value{k}")))
                .collect::<Option<Vec<_>>>()
        };
        match p.state {
            ProviderState::Counter {
                module,
                position,
                held,
            } if is("Position") => {
                if p.is_scriptable() && p.input("Position").is_some() {
                    // Binding auf `Position`: Wert der Quelle, modulo `Module`
                    // [UNBESTÄTIGT, Rückfrage 74 a]; BUG-118: von der Bedienung geschrieben,
                    // solange die Quelle sich seitdem nicht geändert hat, die geschriebene
                    let src = input("Position")?.as_int().rem_euclid(module);
                    Some(ExprValue::Int(if held == Some(src) {
                        position
                    } else {
                        src
                    }))
                } else {
                    Some(ExprValue::Int(position))
                }
            }
            ProviderState::Commutator if is("Result") => {
                let inputs = values(input)?;
                Some(match &p.expression {
                    Some(e) => {
                        let mut ctx = ExprContext::with_value(inputs[0].clone());
                        ctx.inputs = inputs;
                        e.eval(&ctx)
                    }
                    None => ExprValue::Int(0),
                })
            }
            ProviderState::Multiplexer if is("Result") => {
                let k = input("Switch")?.as_int();
                if (1..=9).contains(&k) {
                    input(&format!("Value{k}"))
                } else {
                    Some(ExprValue::Int(0))
                }
            }
            ProviderState::Delayer if is("Result") => input("Value1"),
            ProviderState::Timer if is("Data") => {
                let on = p.input("Accessibility").is_none() || input("Accessibility")?.is_true();
                Some(ExprValue::Int(i64::from(on)))
            }
            ProviderState::Concatenator if is("Result") => {
                let inputs = values(input)?;
                Some(ExprValue::Text(concatenate(&p.expression_source, &inputs)))
            }
            _ => None,
        }
    }

    /// Setzt die Position eines Zählers (modulo `Module`). `false`, wenn es keinen Zähler
    /// dieses Namens gibt.
    pub fn set_position(&mut self, name: &str, value: i64) -> bool {
        match self.get_mut(name).map(|p| &mut p.state) {
            Some(ProviderState::Counter {
                module, position, ..
            }) => {
                *position = value.rem_euclid(*module);
                true
            }
            _ => false,
        }
    }

    /// BUG-118: Wert der Quelle eines gebundenen Zählers beim Schreiben merken (`None`:
    /// ungebunden, nichts zu merken).
    pub fn hold(&mut self, name: &str, source: Option<i64>) {
        if let Some(ProviderState::Counter { module, held, .. }) =
            self.get_mut(name).map(|p| &mut p.state)
        {
            *held = source.map(|v| v.rem_euclid(*module));
        }
    }

    /// Steuersignal an einen Zähler: Position + 1, nach dem letzten Zustand wieder 0 (§9).
    pub fn signal(&mut self, name: &str) -> bool {
        let next = match self.get(name).map(|p| &p.state) {
            Some(ProviderState::Counter { position, .. }) => position + 1,
            _ => return false,
        };
        self.set_position(name, next)
    }
}

/// Eine Verknüpfung (`link`) unter `Bindings`.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    /// `Source`
    pub source: String,
    /// `SourcePin`
    pub source_pin: String,
    /// `TargetPin`
    pub target_pin: String,
    /// `Expression` (übersetzt); `None` ohne Ausdruck oder bei Übersetzungsfehler.
    pub expression: Option<Expression>,
    /// BUG-131 (Antwort 561): Attribut `TextFormat` – Vorlage (`skin-templates.md`), die auf
    /// den Quellwert angewendet wird (z. B. `%IF(%Title,%Title,%FileName)` an
    /// `prvPlayingFileInfo.FileInfo`).
    pub text_format: Option<String>,
}

impl Binding {
    /// Liest alle `link` unter der Eigenschaft `Bindings`. Fehlerhafte Ausdrücke werden mit
    /// Warnung verworfen; die Verknüpfung arbeitet dann ohne Ausdruck
    /// (`skin-binding-expressions.md` §5).
    pub fn parse_all(props: &[Element], label: &str, warnings: &mut Vec<String>) -> Vec<Binding> {
        let Some(b) = props::find(props, "Bindings") else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for l in b.children_named("link") {
            let attr = |n: &str| l.get_attr(n).unwrap_or_default().trim().to_owned();
            let target_pin = attr("TargetPin");
            let expression = match l.get_attr("Expression").map(str::trim) {
                None | Some("") => None,
                Some(src) => match Expression::parse(src) {
                    Ok(e) => Some(e),
                    Err(e) => {
                        warnings.push(format!(
                            "„{label}“, Pin {target_pin}: Ausdruck „{src}“ fehlerhaft ({e}), \
                             Verknüpfung ohne Ausdruck"
                        ));
                        None
                    }
                },
            };
            let text_format = l
                .get_attr("TextFormat")
                .filter(|t| !t.trim().is_empty())
                .map(str::to_owned);
            out.push(Binding {
                source: attr("Source"),
                source_pin: attr("SourcePin"),
                target_pin,
                expression,
                text_format,
            });
        }
        out
    }

    /// Wert am Zielpin: Quellwert, ggf. durch den Ausdruck umgerechnet (§3). `None`, wenn die
    /// Quelle nicht angeboten wird.
    pub fn value(&self, providers: &SkinProviders) -> Option<ExprValue> {
        let v = providers.pin_value(&self.source, &self.source_pin)?;
        Some(self.apply(v))
    }

    /// Rechnet einen Quellwert mit dem Ausdruck um (ohne Ausdruck unverändert).
    pub fn apply(&self, v: ExprValue) -> ExprValue {
        match &self.expression {
            Some(e) => e.eval(&ExprContext::with_value(v)),
            None => v,
        }
    }
}

/// Formatzeile des Concatenators (§9.1): `%TextValueN` → Text des Eingangs N, `%ValueN` → sein
/// Zahlenwert. Längere Namen zuerst.
pub fn concatenate(format: &str, inputs: &[ExprValue]) -> String {
    let mut out = format.to_owned();
    for (k, v) in inputs.iter().enumerate().rev() {
        out = out.replace(&format!("%TextValue{}", k + 1), &v.to_string());
    }
    for (k, v) in inputs.iter().enumerate().rev() {
        let num = match v {
            ExprValue::Float(f) => f.to_string(),
            other => other.as_int().to_string(),
        };
        out = out.replace(&format!("%Value{}", k + 1), &num);
    }
    out
}
