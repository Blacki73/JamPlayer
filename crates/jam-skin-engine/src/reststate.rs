//! Werte eingebauter Quellen (`skin-data-providers.md` v0.5 §10, `skin-layout.md` v0.8 §7.2,
//! §7.10).
//!
//! Die Engine fragt eingebaute Quellen über die Schnittstelle [`PinSource`] ab. Bis es echte
//! Provider gibt, liefert [`RestState`] die Werte des Ruhezustands aus einer Tabelle. Ein echter
//! Player ersetzt sie über [`crate::Form::set_pin_source`].

use std::collections::HashMap;
use std::fmt::Debug;

use crate::expr::ExprValue;

/// Quelle für Pins, die nicht vom Skin selbst kommen. `None` = Quelle bzw. Pin wird (noch) nicht
/// angeboten; für `Visibility` gilt dann die Übergangslösung aus `skin-layout.md` §7.2.
pub trait PinSource: Debug + Send + Sync {
    /// Eingebaute Provider und Aktionen (`prv…`, `ac…`).
    fn builtin(&self, source: &str, pin: &str) -> Option<ExprValue>;
    /// Pins eines Formulars (`<Formular>.Maximize`, `.Active`, `.Visible`).
    fn form_pin(&self, form: &str, pin: &str) -> Option<ExprValue>;
    /// Pins eines Objekts des Formulars außer `Visibility`, das die Engine selbst berechnet
    /// (z. B. `IsActive`).
    fn object_pin(&self, object: &str, pin: &str) -> Option<ExprValue>;
    /// Ist die über `TargetPin="Action"` gebundene Aktion `source.pin` verfügbar?
    /// `object_class` ist die Klasse, wenn `source` ein Objekt des Skins ist.
    fn action_available(&self, source: &str, pin: &str, object_class: Option<&str>) -> bool;
}

/// Ruhezustand als Tabelle (§10): frisches Profil, nichts geladen, gestoppt, Fenster nicht
/// maximiert, Maus nicht über dem Fenster. Schlüssel ohne Beachtung der Groß-/Kleinschreibung.
#[derive(Debug, Clone, PartialEq)]
pub struct RestState {
    builtin: HashMap<(String, String), ExprValue>,
    form: HashMap<String, ExprValue>,
    form_named: HashMap<(String, String), ExprValue>,
    object: HashMap<String, ExprValue>,
    /// Nicht verfügbare Aktionen von Objekten: (Klasse, Pin).
    unavailable_object_actions: Vec<(String, String)>,
}

fn key(s: &str) -> String {
    s.trim().to_ascii_lowercase()
}

impl Default for RestState {
    fn default() -> Self {
        let mut r = RestState::empty();
        let zero = ExprValue::Int(0);
        for (source, pins) in [
            ("prvPlayerState", &["State", "TrackBuffering"][..]),
            (
                "prvPlayingFileInfo",
                &["CoverArt", "MarkAvailable", "WaveformEnabled"][..],
            ),
            ("prvScheduler", &["State", "DisplayValue", "Time"][..]),
            ("acPlayerRepeat", &["State"][..]),
            ("acPlayerShuffle", &["State"][..]),
            ("acPlayerVolumeMute", &["State"][..]),
            ("acPlayerPlayPause", &["State"][..]),
            ("acOptionShutdown", &["State"][..]),
            // nicht verfügbar [UNBESTÄTIGT]
            ("acPlayerRadioCapture", &["Action"][..]),
            ("acPlayerStopAtEnd", &["Action"][..]),
        ] {
            for pin in pins {
                r.set_builtin(source, pin, zero.clone());
            }
        }
        // Playlist angedockt und sichtbar (v0.4)
        r.set_builtin("PlaylistFrameSite", "Visibility", ExprValue::Int(1));
        r.set_form_pin("Maximize", zero.clone());
        // Hauptfenster hat nach dem Anwenden den Fokus [UNBESTÄTIGT]
        r.set_form_pin("Active", ExprValue::Int(1));
        // Visible: 1 nur für AIMPMainForm und PlaylistFrame, sonst 0 (v0.4)
        r.set_form_pin("Visible", zero.clone());
        r.set_named_form_pin("AIMPMainForm", "Visible", ExprValue::Int(1));
        r.set_named_form_pin("PlaylistFrame", "Visible", ExprValue::Int(1));
        // Docked: 0; die Engine setzt 1 für Formulare in sichtbaren Dock-Bereichen (v0.7)
        r.set_form_pin("Docked", zero.clone());
        // weder Fokus noch Maus
        r.set_object_pin("IsActive", zero);
        // eine Playlist, nichts zu blättern (v0.5); Registerleisten-Klassen [UNBESTÄTIGT,
        // Rückfrage 54]
        for class in ["TabControl", "PlaylistTabs"] {
            for pin in ["ScrollUp", "ScrollDown"] {
                r.set_object_action_unavailable(class, pin);
            }
        }
        r
    }
}

impl RestState {
    /// Leere Tabelle (alle Quellen „nicht angeboten“).
    pub fn empty() -> Self {
        RestState {
            builtin: HashMap::new(),
            form: HashMap::new(),
            form_named: HashMap::new(),
            object: HashMap::new(),
            unavailable_object_actions: Vec::new(),
        }
    }

    /// Setzt den Wert einer eingebauten Quelle.
    pub fn set_builtin(&mut self, source: &str, pin: &str, v: ExprValue) {
        self.builtin.insert((key(source), key(pin)), v);
    }

    /// Setzt den Wert eines Formular-Pins (für alle Formulare).
    pub fn set_form_pin(&mut self, pin: &str, v: ExprValue) {
        self.form.insert(key(pin), v);
    }

    /// Setzt den Wert eines Pins für ein bestimmtes Formular (Vorrang vor
    /// [`RestState::set_form_pin`]).
    pub fn set_named_form_pin(&mut self, form: &str, pin: &str, v: ExprValue) {
        self.form_named.insert((key(form), key(pin)), v);
    }

    /// Markiert eine Aktion von Objekten der Klasse `class` als nicht verfügbar.
    pub fn set_object_action_unavailable(&mut self, class: &str, pin: &str) {
        self.unavailable_object_actions.push((key(class), key(pin)));
    }

    /// Setzt den Wert eines Objekt-Pins (für alle Objekte).
    pub fn set_object_pin(&mut self, pin: &str, v: ExprValue) {
        self.object.insert(key(pin), v);
    }
}

impl PinSource for RestState {
    fn builtin(&self, source: &str, pin: &str) -> Option<ExprValue> {
        self.builtin.get(&(key(source), key(pin))).cloned()
    }

    fn form_pin(&self, form: &str, pin: &str) -> Option<ExprValue> {
        self.form_named
            .get(&(key(form), key(pin)))
            .or_else(|| self.form.get(&key(pin)))
            .cloned()
    }

    fn object_pin(&self, _object: &str, pin: &str) -> Option<ExprValue> {
        self.object.get(&key(pin)).cloned()
    }

    /// Eingetragene Werte (z. B. `acPlayerRadioCapture.Action` = 0) entscheiden; Objekt-Aktionen
    /// nach Klasse; alle anderen Aktionen sind verfügbar (§10 v0.5 [UNBESTÄTIGT]).
    fn action_available(&self, source: &str, pin: &str, object_class: Option<&str>) -> bool {
        if let Some(v) = self.builtin(source, pin) {
            return v.is_true();
        }
        if let Some(class) = object_class {
            let k = (key(class), key(pin));
            if self.unavailable_object_actions.contains(&k) {
                return false;
            }
        }
        true
    }
}
