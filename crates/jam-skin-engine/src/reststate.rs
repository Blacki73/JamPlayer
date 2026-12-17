//! Werte eingebauter Quellen (`skin-data-providers.md` v0.5 §10, `skin-layout.md` v0.8 §7.2,
//! §7.10).
//!
//! Die Engine fragt eingebaute Quellen über die Schnittstelle [`PinSource`] ab. Bis es echte
//! Provider gibt, liefert [`RestState`] die Werte des Ruhezustands aus einer Tabelle. Ein echter
//! Player ersetzt sie über [`crate::Form::set_pin_source`].

use std::collections::HashMap;
use std::fmt::Debug;

use crate::expr::ExprValue;
use crate::template::TextValue;

/// Quelle für Pins, die nicht vom Skin selbst kommen. `None` = Quelle bzw. Pin wird (noch) nicht
/// angeboten; für `Visibility` gilt dann die Übergangslösung aus `skin-layout.md` §7.2.
pub trait PinSource: Debug + Send + Sync {
    /// Eingebaute Provider und Aktionen (`prv…`, `ac…`).
    fn builtin(&self, source: &str, pin: &str) -> Option<ExprValue>;
    /// Pins eines Formulars (`<Formular>.Maximize`, `.Active`, `.Visible`).
    fn form_pin(&self, form: &str, pin: &str) -> Option<ExprValue>;
    /// Pins eines Objekts des Formulars außer `Visibility`, das die Engine selbst berechnet
    /// (z. B. `IsActive`, `<TabControl>.Viewport`); `class` ist die Klasse des Objekts.
    fn object_pin(&self, object: &str, class: Option<&str>, pin: &str) -> Option<ExprValue>;
    /// Ist die über `TargetPin="Action"` gebundene Aktion `source.pin` verfügbar?
    /// `object_class` ist die Klasse, wenn `source` ein Objekt des Skins ist.
    fn action_available(&self, source: &str, pin: &str, object_class: Option<&str>) -> bool;
    /// Wert für eine Textanzeige, deren `DisplayValue` an `source.pin` gebunden ist
    /// (`skin-text.md` §1.2); `None` = die Quelle liefert keinen Wert (Anzeige leer).
    /// `object_class` ist die Klasse, wenn `source` ein Objekt des Skins ist.
    fn display_value(
        &self,
        _source: &str,
        _object_class: Option<&str>,
        _pin: &str,
    ) -> Option<TextValue> {
        None
    }
}

/// Ruhezustand als Tabelle (§10): frisches Profil, nichts geladen, gestoppt, Fenster nicht
/// maximiert, Maus nicht über dem Fenster. Schlüssel ohne Beachtung der Groß-/Kleinschreibung.
#[derive(Debug, Clone, PartialEq)]
pub struct RestState {
    builtin: HashMap<(String, String), ExprValue>,
    form: HashMap<String, ExprValue>,
    form_named: HashMap<(String, String), ExprValue>,
    object: HashMap<String, ExprValue>,
    /// Objekt-Pins nach Klasse: (Klasse, Pin) → Wert (Vorrang vor `object`).
    object_class: HashMap<(String, String), ExprValue>,
    /// Nicht verfügbare Aktionen von Objekten: (Klasse, Pin).
    unavailable_object_actions: Vec<(String, String)>,
    /// Präfixe eingebauter Aktionen, deren `Action` nicht verfügbar ist (z. B. `acPlayableFile`).
    unavailable_action_prefixes: Vec<String>,
    /// Werte für Textanzeigen: (Quelle oder Klasse, Pin) → Wert (§1.2 von `skin-text.md`).
    display: HashMap<(String, String), TextValue>,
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
            // nicht verfügbar: beobachtet (v0.9) bzw. [UNBESTÄTIGT] für StopAtEnd
            ("acPlayerRadioCapture", &["Action"][..]),
            ("acPlayerStopAtEnd", &["Action"][..]),
            ("acPlayerRepeatPartAB", &["Action"][..]),
            ("acPlaylistFocusedItemShowQTE", &["Action"][..]),
            ("acPlaylistOpenFolderWithSelectedFile", &["Action"][..]),
            // keine Hintergrundaufgabe der Bibliothek (v0.10)
            ("prvMusicLibraryManager", &["BackgroundTaskCount"][..]),
        ] {
            for pin in pins {
                r.set_builtin(source, pin, zero.clone());
            }
        }
        // alle `acPlayableFile…`-Aktionen: kein Titel geladen (v0.9)
        r.set_action_prefix_unavailable("acPlayableFile");
        // Name der Gruppierungsvorlage (v0.10, Sprache `english`)
        r.set_builtin(
            "prvMusicLibraryManager",
            "GroupingPresets",
            ExprValue::Text("No grouping".into()),
        );
        // Ruhewerte gebundener Textanzeigen (`skin-text.md` §1.2 v0.7); Dateiinfo, Dateiname,
        // Einschlafzeit, Hintergrundaufgabe und Zeitplaner liefern keinen Wert (leer)
        let zero_time = TextValue::Time { ms: 0, days: false };
        for pin in ["TrackPosition", "TrackDuration", "TrackPositionRemaining"] {
            r.set_display("prvPlayerState", pin, zero_time.clone());
        }
        r.set_display(
            "prvEqualizer",
            "Preset",
            TextValue::Text("User defined preset".into()),
        );
        r.set_display(
            "prvPlaylistManager",
            "ActivePlaylistName",
            TextValue::Text("Default".into()),
        );
        r.set_display(
            "prvMusicLibraryManager",
            "GroupingPresets",
            TextValue::Text("No grouping".into()),
        );
        // `Playlist` als Quellenname oder Klasse (Rückfrage 69 a)
        r.set_display("Playlist", "Count", TextValue::Number(0));
        r.set_display(
            "Playlist",
            "Duration",
            TextValue::Time { ms: 0, days: true },
        );
        r.set_display("Playlist", "Size", TextValue::Text("0 B".into()));
        // v0.8: Inhaltsangabe Anzahl / Dauer / Größe
        r.set_display(
            "Playlist",
            "ContentInfo",
            TextValue::Text("0 / 00:00:00:00 / 0 B".into()),
        );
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
            // alle Registerkarten passen (v0.10)
            r.set_object_class_pin(class, "Viewport", ExprValue::Int(0));
        }
        r
    }
}

impl RestState {
    /// Ruhezustand für einen Skin (`skin-text.md` §1.2 v0.8): maßgeblich ist das
    /// Ursprungsformat vor einer Umwandlung (`Skin::source_format`, BUG-005), sonst `format`.
    pub fn for_skin(skin: &jam_skin_format::Skin) -> Self {
        Self::for_format(&skin.source_format.unwrap_or(skin.format))
    }

    /// Ruhezustand für einen Skin im Containerformat `format` (`skin-text.md` §1.2 v0.8):
    /// in ACS3 zeigt `prvSleepTime.Time` `00:00:00`, sonst bleibt es leer
    /// [UNBESTÄTIGT für ACS4].
    pub fn for_format(format: &jam_skin_format::container::ContainerFormat) -> Self {
        use jam_skin_format::container::ContainerFormat as F;
        let mut r = RestState::default();
        if matches!(format, F::Acs3A | F::Acs3B) {
            // Die Umwandlung benennt die Quelle in `prvScheduler` um (`skin-migration.md`
            // §4.6); beide Namen zeigen den Ruhewert (BUG-005)
            for source in ["prvSleepTime", "prvScheduler"] {
                r.set_display(source, "Time", TextValue::Time { ms: 0, days: false });
            }
        }
        r
    }

    /// Leere Tabelle (alle Quellen „nicht angeboten“).
    pub fn empty() -> Self {
        RestState {
            builtin: HashMap::new(),
            form: HashMap::new(),
            form_named: HashMap::new(),
            object: HashMap::new(),
            object_class: HashMap::new(),
            unavailable_object_actions: Vec::new(),
            unavailable_action_prefixes: Vec::new(),
            display: HashMap::new(),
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

    /// Markiert `Action` aller eingebauten Aktionen mit diesem Namenspräfix als nicht verfügbar
    /// (Wert 0).
    pub fn set_action_prefix_unavailable(&mut self, prefix: &str) {
        self.unavailable_action_prefixes.push(key(prefix));
    }

    /// Setzt den Wert eines Pins für alle Objekte der Klasse `class`.
    pub fn set_object_class_pin(&mut self, class: &str, pin: &str, v: ExprValue) {
        self.object_class.insert((key(class), key(pin)), v);
    }

    /// Setzt den Wert einer Textanzeige, die an `source.pin` gebunden ist; `source` ist der
    /// Name einer Quelle oder die Klasse eines Objekts.
    pub fn set_display(&mut self, source: &str, pin: &str, v: TextValue) {
        self.display.insert((key(source), key(pin)), v);
    }

    /// Setzt den Wert eines Objekt-Pins (für alle Objekte).
    pub fn set_object_pin(&mut self, pin: &str, v: ExprValue) {
        self.object.insert(key(pin), v);
    }
}

impl PinSource for RestState {
    fn builtin(&self, source: &str, pin: &str) -> Option<ExprValue> {
        let (s, p) = (key(source), key(pin));
        if let Some(v) = self.builtin.get(&(s.clone(), p.clone())) {
            return Some(v.clone());
        }
        (p == "action"
            && self
                .unavailable_action_prefixes
                .iter()
                .any(|x| s.starts_with(x.as_str())))
        .then_some(ExprValue::Int(0))
    }

    fn form_pin(&self, form: &str, pin: &str) -> Option<ExprValue> {
        self.form_named
            .get(&(key(form), key(pin)))
            .or_else(|| self.form.get(&key(pin)))
            .cloned()
    }

    fn object_pin(&self, _object: &str, class: Option<&str>, pin: &str) -> Option<ExprValue> {
        class
            .and_then(|c| self.object_class.get(&(key(c), key(pin))))
            .or_else(|| self.object.get(&key(pin)))
            .cloned()
    }

    fn display_value(
        &self,
        source: &str,
        object_class: Option<&str>,
        pin: &str,
    ) -> Option<TextValue> {
        self.display
            .get(&(key(source), key(pin)))
            .or_else(|| object_class.and_then(|c| self.display.get(&(key(c), key(pin)))))
            .cloned()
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
