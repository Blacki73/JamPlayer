//! Provider des Skins (`skin/providers`) und Bindings (`skin-data-providers.md` v0.2,
//! `skin-object-model.md` §6).
//!
//! Umgesetzt ist der Zähler `LogicalOperatorCounter` (§9). Weitere Provider kommen als neue
//! Varianten von [`ProviderState`] hinzu; eingebaute Provider des Players (`prv…`, `ac…`) als
//! weitere Quelle in [`SkinProviders::pin_value`].

use jam_skin_format::xml::Element;

use crate::expr::{ExprContext, ExprValue, Expression};
use crate::props;

/// Zustand eines Providers des Skins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderState {
    /// `LogicalOperatorCounter`: Zähler mit `module` Zuständen (§9).
    Counter {
        /// `Module` (mindestens 1)
        module: i64,
        /// `Position`
        position: i64,
    },
    /// Klasse noch nicht umgesetzt.
    Unsupported,
}

/// Ein Provider des Skins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinProvider {
    /// `name`
    pub name: String,
    /// `class`
    pub class: String,
    /// Zustand
    pub state: ProviderState,
}

/// Alle Provider des Skins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
            let state = if class.eq_ignore_ascii_case("LogicalOperatorCounter") {
                let int = |n: &str| props::value(&ps, n).and_then(props::parse_int);
                let module = i64::from(int("Module").unwrap_or(1).max(1));
                // Anfangswert = PositionDefault, Vorgabe 0 (§9); außerhalb des Bereichs
                // modulo Module [UNBESTÄTIGT, Rückfrage 40]
                let position = i64::from(int("PositionDefault").unwrap_or(0)).rem_euclid(module);
                ProviderState::Counter { module, position }
            } else {
                ProviderState::Unsupported
            };
            list.push(SkinProvider {
                name: name.to_owned(),
                class: class.to_owned(),
                state,
            });
        }
        SkinProviders { list }
    }

    /// Provider nach Namen (ohne Beachtung der Groß-/Kleinschreibung).
    pub fn get(&self, name: &str) -> Option<&SkinProvider> {
        self.list.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut SkinProvider> {
        self.list
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// Alle Provider.
    pub fn iter(&self) -> impl Iterator<Item = &SkinProvider> {
        self.list.iter()
    }

    /// Wert eines Pins (`Data: Integer`); `None`, wenn Quelle oder Pin noch nicht angeboten
    /// werden.
    pub fn pin_value(&self, source: &str, pin: &str) -> Option<ExprValue> {
        let p = self.get(source)?;
        match p.state {
            ProviderState::Counter { position, .. } if pin.eq_ignore_ascii_case("Position") => {
                Some(ExprValue::Int(position))
            }
            _ => None,
        }
    }

    /// Setzt die Position eines Zählers (modulo `Module`). `false`, wenn es keinen Zähler
    /// dieses Namens gibt.
    pub fn set_position(&mut self, name: &str, value: i64) -> bool {
        match self.get_mut(name).map(|p| &mut p.state) {
            Some(ProviderState::Counter { module, position }) => {
                *position = value.rem_euclid(*module);
                true
            }
            _ => false,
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
            out.push(Binding {
                source: attr("Source"),
                source_pin: attr("SourcePin"),
                target_pin,
                expression,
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
