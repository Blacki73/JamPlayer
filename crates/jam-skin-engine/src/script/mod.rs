//! Skript-Interpreter für Skin-Skripte (`skin-script.md`, `skin-script-runtime.md` v0.3).
//!
//! Der Syntaxbaum kommt aus `jam_skin_format::script`; dieses Modul führt ihn aus. Objekte des
//! Skins (Elemente, Provider, Formulare, Ressourcen, Aktionen) erreicht ein Skript über den
//! [`ScriptHost`], den [`crate::Form`] umsetzt. Teil 1 (Phase 5 Schritt 3n): Sprache,
//! globale Funktionen §4.1–§4.7, `TComponent.Get`/`Set`, freistehende Verknüpfungssätze.

mod builtins;
mod fmt;
mod interp;
mod value;

pub use builtins::{args_object, hsl_to_rgb, hsv_to_rgb, rgb_to_hsl, rgb_to_hsv};
pub use interp::{EntryArg, Interp, Limits, RunError, Slot};
pub use value::{float_to_str, HostKind, HostRef, Obj, Value, VisData};

use jam_skin_format::script::Program;

/// Verbindung eines Skripts zum Skin und Player.
pub trait ScriptHost {
    /// `FindObject(Name)`: Element, Provider, Formular oder Aktion; `None` → `nil`.
    fn find_object(&mut self, name: &str) -> Option<HostRef>;
    /// `FindResource(Name)`; `None` → `nil`.
    fn find_resource(&mut self, name: &str) -> Option<HostRef>;
    /// `Obj.Get(Eigenschaft)`.
    fn get(&mut self, obj: &HostRef, prop: &str) -> Result<Value, String>;
    /// `Obj.Set(Eigenschaft, Wert)`.
    fn set(&mut self, obj: &HostRef, prop: &str, value: &Value) -> Result<(), String>;
    /// Sonstige Methode (`Execute`, `BeginUpdate`, `EndUpdate`, `Dock`, `Undock` …).
    fn call(&mut self, obj: &HostRef, method: &str, args: &[Value]) -> Result<Value, String>;
    /// Wert eines Provider-Ausgangs mit optionalem Ausdruck und Textformat
    /// (`BindingsGetDataAs…`, runtime §4.1).
    fn binding_value(
        &mut self,
        source: &str,
        pin: &str,
        expression: &str,
        text_format: &str,
    ) -> Result<Value, String>;
    /// BUG-135: `ApplySkin(Name)` (`skin-script-runtime.md` §4.1) – installierten Skin
    /// anwenden; `false` = nicht angenommen.
    fn apply_skin(&mut self, _name: &str) -> bool {
        false
    }
    /// `BeginUpdateResources`.
    fn begin_update_resources(&mut self) {}
    /// `EndUpdateResources`.
    fn end_update_resources(&mut self) {}
    /// `ConfigGet`; `None` → Vorgabewert.
    fn config_get(&mut self, key: &str) -> Option<Value>;
    /// `ConfigSet`.
    fn config_set(&mut self, key: &str, value: Value);
    /// Methode der Verknüpfungen eines Host-Objekts (`LinkAdd`, `LinkFind`, `LinkDelete`,
    /// `GetDataAs…`, `ExecuteAction`; runtime §3.2). `LinkAdd`/`LinkFind` liefern
    /// [`Obj::HostLink`] bzw. `nil`.
    fn bindings_call(
        &mut self,
        owner: &HostRef,
        method: &str,
        _args: &[Value],
    ) -> Result<Value, String> {
        Err(format!(
            "„{}“: Bindings.{method} nicht unterstützt",
            owner.name
        ))
    }
    /// Eigenschaft einer Verknüpfung eines Host-Objekts lesen (runtime §3.3).
    fn link_get(&mut self, owner: &HostRef, pin: &str, prop: &str) -> Result<Value, String> {
        Err(format!("„{}“.{pin}: {prop} nicht lesbar", owner.name))
    }
    /// Eigenschaft einer Verknüpfung eines Host-Objekts setzen (runtime §3.3).
    fn link_set(
        &mut self,
        owner: &HostRef,
        pin: &str,
        prop: &str,
        _value: &Value,
    ) -> Result<(), String> {
        Err(format!("„{}“.{pin}: {prop} nicht setzbar", owner.name))
    }
    /// Protokoll (`OutputDebugString`, Hinweise).
    fn log(&mut self, message: &str);
    /// Jetzt als `TDateTime`.
    fn now(&mut self) -> f64 {
        fmt::now()
    }
}

/// Ruft `Execute` (bzw. `entry`) eines Programms auf und liefert das Ergebnis oder den
/// Laufzeitfehler.
pub fn run(
    program: &Program,
    host: &mut dyn ScriptHost,
    owner: Value,
    entry: &str,
    args: Vec<EntryArg>,
    seed: u64,
    limits: Limits,
) -> Result<Value, RunError> {
    // H2: Panik im Interpreter (oder in einem Host-Aufruf) wird zum Laufzeitfehler des
    // Skripts; die Oberfläche meldet ihn wie jeden anderen Skriptfehler.
    jam_core::guard("Skript", || {
        let mut it = Interp::new(program, host, owner, seed, limits);
        it.call_entry(entry, args)
    })
    .unwrap_or_else(|message| Err(RunError { message, pos: None }))
}
