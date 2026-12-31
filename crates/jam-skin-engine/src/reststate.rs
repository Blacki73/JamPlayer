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
    /// Verfügbarkeit, falls `source.pin` ein Aktions-Pin ist (`skin-data-providers.md` §10
    /// v0.15: an `Visibility` gebunden liefert er 1/0); `None` für andere Pins.
    /// `object_class` ist die Klasse, wenn `source` ein Objekt des Skins ist.
    fn action_pin(&self, _source: &str, _pin: &str, _object_class: Option<&str>) -> Option<bool> {
        None
    }
    /// Position (0…1) eines Schiebereglers, dessen `Action` an `source.pin` gebunden ist
    /// (`skin-data-providers.md` §10 v0.16); `None` = unbekannt.
    fn slider_position(&self, _source: &str, _pin: &str) -> Option<f64> {
        None
    }
    /// Registerkarten eines `TabControl`, dessen `Action` an `source.pin` gebunden ist
    /// (`skin-list-controls.md` §1.1); die erste ist aktiv. `None` = keine Karten.
    fn tabs(&self, _source: &str, _pin: &str) -> Option<Vec<String>> {
        None
    }
    /// `PositionSmallChange` des Schiebereglers an `source.pin` (`skin-data-providers.md` §4):
    /// Schritt je Mausrad-Raste als Anteil 0…1, Vorgaben nach [`default_slider_step`].
    fn slider_step(&self, source: &str, _pin: &str) -> f64 {
        default_slider_step(source)
    }
    /// Inhalt der aktiven Playlist (`skin-list-controls.md` §3.6); `None` = keine.
    fn playlist(&self) -> Option<&crate::playback::PlaylistData> {
        None
    }
    /// Cover der Datei einer Quelle (`<Quelle>.CoverArt`, z. B. `prvPlayingFileInfo`,
    /// `prvQFI`; W3); `None` = kein Cover (Ersatzbild des Skins, `skin-layout.md` §7.17).
    fn cover(&self, _source: &str) -> Option<std::sync::Arc<jam_render::ScaledImage>> {
        None
    }
    /// Inhalt der Musikbibliothek (W2, `skin-library.md` §2); `None` = Ruhezustand.
    fn library(&self) -> Option<&crate::library::LibraryView> {
        None
    }
    /// Aktive Registerkarte eines `TabControl` an `source.pin` (Vorgabe die erste).
    fn active_tab(&self, _source: &str, _pin: &str) -> usize {
        0
    }
    /// `PositionDefault` als Anteil 0…1 (Rechtsklick, `ui-behaviour.md` v0.2 §2.3); `None` =
    /// nicht festgelegt. Vorgaben nach [`default_slider_position`].
    fn slider_default(&self, source: &str, pin: &str) -> Option<f64> {
        default_slider_position(source, pin)
    }
    /// `PositionImmediateChanging` (`skin-data-providers.md` §4): Wert beim Ziehen laufend
    /// übernehmen. Vorgabe: laufend, außer für die Wiedergabeposition (`prvPlayerState`),
    /// die erst beim Loslassen übernommen wird [Übergangslösung, Rückfrage 130].
    fn slider_immediate(&self, source: &str, _pin: &str) -> bool {
        !source.trim().eq_ignore_ascii_case("prvPlayerState")
    }
}

/// Bereich (`PositionMin`, `PositionMax`) und `PositionDefault` der Regler-Provider
/// (`skin-data-providers-katalog.md`, Vorgaben); `None` = Vorgabe nicht festgelegt.
const SLIDER_RANGES: &[(&str, f64, f64, Option<f64>)] = &[
    ("prvBalance", -1.0, 1.0, Some(0.0)),
    ("prvChorus", 0.0, 1.0, Some(0.0)),
    ("prvEcho", 0.0, 1.0, Some(0.0)),
    ("prvEnhancer", 1.0, 5.0, Some(1.0)),
    ("prvFlanger", 0.0, 1.0, Some(0.0)),
    ("prvPitch", -10.0, 10.0, Some(0.0)),
    ("prvReverb", 0.0, 1.0, Some(0.0)),
    ("prvSpeed", 0.5, 3.0, Some(1.0)),
    // Vorgabe 0.0 liegt unter PositionMin 0.8 (Katalog): auf den Bereich begrenzt
    ("prvTempo", 0.8, 3.0, Some(0.0)),
    ("prvTrueBass", 0.0, 2.0, Some(0.0)),
    ("prvVolume", 0.0, 1.0, None),
];

fn slider_range(source: &str) -> Option<(f64, f64, Option<f64>)> {
    SLIDER_RANGES
        .iter()
        .find(|(s, ..)| s.eq_ignore_ascii_case(source.trim()))
        .map(|&(_, lo, hi, d)| (lo, hi, d))
}

/// Schritt je Mausrad-Raste (Anteil 0…1) nach den Profil-Vorgaben (Antwort 130 b):
/// Lautstärke 2 % (`VolumeInc=2`), Tempo und Geschwindigkeit 1 Einheit (`TempoInc=1`,
/// `SpeedInc=1`), andere Regler 0,02 der Spanne. Die Position (`prvPlayerState`, 5 s,
/// `SeekInc=5`) hängt von der Titeldauer ab; ohne sie 0.
pub fn default_slider_step(source: &str) -> f64 {
    let s = source.trim();
    if s.eq_ignore_ascii_case("prvPlayerState") {
        return 0.0;
    }
    match slider_range(s) {
        Some((lo, hi, _))
            if s.eq_ignore_ascii_case("prvTempo") || s.eq_ignore_ascii_case("prvSpeed") =>
        {
            1.0 / (hi - lo)
        }
        _ => 0.02,
    }
}

/// `PositionDefault` als Anteil des Bereichs; Equalizer-Bänder und Vorverstärkung 0,5
/// (Mitte, wie im Ruhezustand) [UNBESTÄTIGT].
pub fn default_slider_position(source: &str, pin: &str) -> Option<f64> {
    if source.trim().eq_ignore_ascii_case("prvEqualizer") {
        let p = pin.trim().to_ascii_lowercase();
        let band = p
            .strip_prefix("band")
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| n < 20);
        return (band || p == "preamp").then_some(0.5);
    }
    let (lo, hi, d) = slider_range(source)?;
    Some(((d? - lo) / (hi - lo)).clamp(0.0, 1.0))
}

/// Aktions-Schnittstelle des Players: führt eine Aktion (`ac…`) aus, z. B. nach `Execute` in
/// einem Skript (`skin-script-runtime.md` §3.1) oder einem Klick auf ein Element mit
/// `Action`-Binding. Liefert, ob die Aktion ausgeführt wurde.
pub trait ActionHandler: Debug + Send + Sync {
    /// Aktion `name` ausführen.
    fn execute(&self, name: &str) -> bool;

    /// BUG-135: Skript `ApplySkin(Name)` – den installierten Skin `name` anwenden (Suche und
    /// Wechsel macht der Player, nachdem das Skript fertig ist); `''` = Standard-Skin.
    /// `false` = nicht angenommen (ohne Player).
    fn apply_skin(&self, _name: &str) -> bool {
        false
    }
    /// Klick auf ein Element, dessen `Action` an den Pin `pin` eines Objekts eines anderen
    /// Formulars bzw. eines Formulars `source` gebunden ist (H5c, Antwort 451 Nr. 1): neuer
    /// Wert `value` (Ergebnis des Ausdrucks bzw. umgeschaltet). Liefert, ob es übernommen
    /// wurde; sonst geht `source.pin` als Aktion an [`ActionHandler::execute`]. Vorgabe: nein.
    fn set_pin(&self, _source: &str, _pin: &str, _value: &ExprValue) -> bool {
        false
    }
    /// Neuen Wert `value` (0…1) eines Schiebereglers übernehmen, dessen `Action` an
    /// `source.pin` gebunden ist (`ui-behaviour.md` §2.3). Liefert, ob er übernommen wurde.
    fn set_slider(&self, _source: &str, _pin: &str, _value: f64) -> bool {
        false
    }
    /// Eintrag `index` (0-basiert) der aktiven Playlist abspielen (Doppelklick, T4). Liefert,
    /// ob es ausgeführt wurde.
    fn play_entry(&self, _index: usize) -> bool {
        false
    }
    /// Einträge `indices` (0-basiert, aufsteigend) der angezeigten Playlist entfernen (Entf,
    /// U2). Liefert, ob es ausgeführt wurde.
    fn remove_entries(&self, _indices: &[usize]) -> bool {
        false
    }
    /// Einträge `indices` (aufsteigend) in ihrer Reihenfolge vor die Stelle `to` der bisherigen
    /// Liste verschieben (`to` = Länge: ans Ende; Ziehen, U2). Liefert, ob es ausgeführt wurde.
    fn move_entries(&self, _indices: &[usize], _to: usize) -> bool {
        false
    }
    /// Bewertung `value` (0…5) für die Datei der Quelle `source` setzen (`Rating`, W3:
    /// `prvPlayingFileInfo`, `prvQFI`). Liefert, ob es ausgeführt wurde.
    fn set_rating(&self, _source: &str, _value: u8) -> bool {
        false
    }
    /// Bewertung `value` (0…5) für die Einträge `indices` der angezeigten Playlist setzen
    /// (Bewertungsbilder `ItemMarks`, W3). Liefert, ob es ausgeführt wurde.
    fn rate_entries(&self, _indices: &[usize], _value: u8) -> bool {
        false
    }
    /// Klick auf Registerkarte `index` eines `TabControl` mit Datenquelle `source.pin`
    /// (W5: Playlist-Karten `prvPlaylistManager.Action`). Liefert, ob es ausgeführt wurde.
    fn select_tab(&self, _source: &str, _pin: &str, _index: usize) -> bool {
        false
    }
    /// Einträge der angezeigten Playlist (0-basiert) wurden auf Registerkarte `tab` des
    /// `TabControl` mit Datenquelle `source.pin` gezogen (F6a, BUG-032): verschieben, mit Strg
    /// kopieren (`copy`). Liefert, ob es übernommen wurde. Vorgabe: nein.
    fn drop_on_tab(
        &self,
        _source: &str,
        _pin: &str,
        _tab: usize,
        _entries: &[usize],
        _copy: bool,
    ) -> bool {
        false
    }
    /// Ein gesperrter Knopf (Aktion `name` nicht verfügbar) wurde gedrückt (F6b). Vorgabe:
    /// nichts.
    fn unavailable_pressed(&self, _name: &str) {}
    /// Ein Knopf ohne Aktion, Menü und Skript-Ereignis wurde gedrückt (F6b). Vorgabe: nichts.
    fn no_effect(&self, _element: &str) {}
    /// BUG-127: Verweis `[url=Adresse]` in einer Textanzeige ohne `OnHyperlinkClick` angeklickt:
    /// Adresse öffnen. Liefert, ob es geschah. Vorgabe: nein.
    fn open_url(&self, _url: &str) -> bool {
        false
    }
    /// Ein Knopf hat ein `PopupMenu`, das der Player nicht anbietet (F6a). Vorgabe: nichts.
    fn unknown_menu(&self, _name: &str) {}
    /// Registerkarte `from` per Ziehen auf die Stelle `to` verschieben (X2, Playlist-Karten
    /// `prvPlaylistManager`). Liefert, ob es ausgeführt wurde.
    fn move_tab(&self, _source: &str, _pin: &str, _from: usize, _to: usize) -> bool {
        false
    }
}

/// Formulare, die als eigenes Fenster erscheinen und sich dabei selbst sichtbar sehen
/// (`skin-forms.md` §2–§4, V3): Im eigenen Fenster gilt `<Formular>.Visible` = 1, auch im
/// Ruhebild von `skin-render` (Rückfrage 207).
pub const WINDOW_FORMS: [&str; 4] = ["InfoBoxWindow", "QFI", "TrayControl", "TrayControlFlow"];

/// Ruhezustand eines Formulars: [`RestState::default`], für [`WINDOW_FORMS`] zusätzlich
/// `<Formular>.Visible` = 1.
pub fn rest_for_form(name: &str) -> RestState {
    let mut r = RestState::default();
    if WINDOW_FORMS.iter().any(|f| f.eq_ignore_ascii_case(name)) {
        r.set_named_form_pin(name, "Visible", ExprValue::Int(1));
    }
    r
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
    /// Schieberegler-Positionen (Quelle, Pin) → 0…1 (Vorrang vor den Katalogwerten).
    sliders: HashMap<(String, String), f64>,
    /// Schritt je Raste (Quelle) → Anteil 0…1 (Vorrang vor [`default_slider_step`]).
    steps: HashMap<String, f64>,
    /// Inhalt der aktiven Playlist (T4).
    playlist: Option<crate::playback::PlaylistData>,
    /// Inhalt der Musikbibliothek (W2).
    library: Option<crate::library::LibraryView>,
    /// Cover je Quelle (W3).
    covers: HashMap<String, crate::playback::CoverArt>,
    /// Registerkarten der Playlists (W5): Namen und aktive Karte; `None` = Ruhezustand.
    playlist_tabs: Option<(Vec<String>, usize)>,
    /// Pins, die zugleich Aktion und Zustand sind (z. B. `prvEqualizer.Enabled`): als Aktion
    /// immer verfügbar, unabhängig vom Zustandswert (U5).
    toggles: Vec<(String, String)>,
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
            ("prvPlayingFileInfo", &["CoverArt", "MarkAvailable"][..]),
            // Schnellinfo ohne Eintrag (V3, wie `prvPlayingFileInfo`)
            ("prvQFI", &["CoverArt", "MarkAvailable"][..]),
            ("prvScheduler", &["State", "DisplayValue", "Time"][..]),
            ("acPlayerRepeat", &["State"][..]),
            ("acPlayerShuffle", &["State"][..]),
            ("acPlayerVolumeMute", &["State"][..]),
            ("acPlayerPlayPause", &["State"][..]),
            ("acOptionShutdown", &["State"][..]),
            // nicht verfügbar: beobachtet (v0.9) bzw. [UNBESTÄTIGT] für StopAtEnd
            ("acPlayerRadioCapture", &["Action"][..]),
            // Y6: wie `acPlayerRadioCapture` nur bei einem Radiostrom [UNBESTÄTIGT]
            ("acPlayerRadioCaptureSingleTrack", &["Action"][..]),
            ("acPlayerStopAtEnd", &["Action"][..]),
            ("acPlayerRepeatPartAB", &["Action"][..]),
            ("acPlaylistFocusedItemShowQTE", &["Action"][..]),
            ("acPlaylistOpenFolderWithSelectedFile", &["Action"][..]),
            // keine Hintergrundaufgabe der Bibliothek (v0.10)
            ("prvMusicLibraryManager", &["BackgroundTaskCount"][..]),
            // R2 (BUG-056, Katalog): ohne Aufnahme, ohne „Stopp nach dem Titel“, ohne
            // Zeitplaner blinkt nichts; Position und Dauer 0; keine A-B-Auswahl
            // [UNBESTÄTIGT: Ruhewerte, Rückfrage 487]
            ("acPlayerRadioCapture", &["State", "Flashing"][..]),
            ("acPlayerStop", &["Flashing"][..]),
            ("acPlayerPauseOnNextTrack", &["State", "Flashing"][..]),
            ("prvScheduler", &["Flashing"][..]),
            (
                "prvPlayerState",
                &["TrackDuration", "TrackPosition", "TrackSelection"][..],
            ),
            ("TrayControl", &["State"][..]),
        ] {
            for pin in pins {
                r.set_builtin(source, pin, zero.clone());
            }
        }
        // R2: Texte ohne Wert leer (Aufnahmedatei, Name der Playlist im Ruhezustand)
        r.set_builtin(
            "acPlayerRadioCapture",
            "RecordingFileName",
            ExprValue::Text(String::new()),
        );
        r.set_builtin(
            "prvPlaylistManager",
            "ActivePlaylistName",
            ExprValue::Text("Default".into()),
        );
        // Einstellung „Wellenform-Navigator“ an, unabhängig vom Titel (v0.13)
        r.set_builtin("prvPlayingFileInfo", "WaveformEnabled", ExprValue::Int(1));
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
        r.set_display(
            "prvEqualizer",
            "Preset",
            TextValue::Text(crate::playback::EQ_CUSTOM_PRESET.into()),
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
        // v0.11: Bibliothekstabelle wie die Playlist (`skin-text.md` §1.2)
        r.set_display("MLTable", "Count", TextValue::Number(0));
        r.set_display("MLTable", "Duration", TextValue::Time { ms: 0, days: true });
        r.set_display("MLTable", "Size", TextValue::Text("0 B".into()));
        // `skin-list-controls.md` §3.4: Tabelle ohne Gruppen
        r.set_builtin("MLTable", "GroupMode", ExprValue::Int(0));
        // v0.12: Inhaltsangabe der Bibliothekstabelle wie `Playlist.ContentInfo`
        r.set_display(
            "MLTable",
            "ContentInfo",
            TextValue::Text("0 / 00:00:00:00 / 0 B".into()),
        );
        // v0.10: Zeitplaner-Zeit immer 00:00:00 (auch nach Umwandlung aus ACS3, wo
        // `prvSleepTime` zu `prvScheduler` wird, BUG-005); `prvSleepTime.Time` bleibt leer
        r.set_display("prvScheduler", "Time", zero_time.clone());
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
        // Nachtmodus aus (`skin-data-providers.md` §9.1 v0.12, beobachtet)
        r.set_form_pin("NightMode", zero.clone());
        // weder Fokus noch Maus
        r.set_object_pin("IsActive", zero);
        // eine Playlist, nichts zu blättern (v0.5); Registerleisten-Klassen [UNBESTÄTIGT,
        // Rückfrage 54]
        // `skin-list-controls.md` §2.3: leeres Suchfeld ohne Fokus; `Cancel` nicht verfügbar
        r.set_object_class_pin("SearchEdit", "Text", ExprValue::Text(String::new()));
        r.set_object_class_pin("SearchEdit", "Focused", ExprValue::Int(0));
        r.set_object_class_pin("SearchEdit", "Cancel", ExprValue::Int(0));
        r.set_object_action_unavailable("SearchEdit", "Cancel");
        for class in ["TabControl", "PlaylistTabs"] {
            for pin in ["ScrollUp", "ScrollDown"] {
                r.set_object_action_unavailable(class, pin);
            }
            // alle Registerkarten passen (v0.10)
            r.set_object_class_pin(class, "Viewport", ExprValue::Int(0));
        }
        // leere Liste, kein Bildlauf nötig (v0.14, beobachtet für `Playlist`; MLTable und
        // MLGroupingTree [UNBESTÄTIGT])
        for class in ["Playlist", "MLTable", "MLGroupingTree"] {
            r.set_object_class_pin(class, "Viewport", ExprValue::Int(0));
        }
        // Wiedergabe-Pins im Ruhezustand (`skin-data-providers.md` §11 v0.17, „gestoppt“):
        // Zeiten 00:00:00, `Progress` 0.00%, BitRate 0, SampleRate 000, Mark 0, Lautstärke
        // 0,8, Playlist `Default`
        crate::playback::PlaybackState::default().apply(&mut r);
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
            object_class: HashMap::new(),
            unavailable_object_actions: Vec::new(),
            unavailable_action_prefixes: Vec::new(),
            display: HashMap::new(),
            sliders: HashMap::new(),
            steps: HashMap::new(),
            playlist: None,
            library: None,
            covers: HashMap::new(),
            playlist_tabs: None,
            toggles: Vec::new(),
        }
    }

    /// Setzt einen Umschalter: Zustand `on` als Wert von `source.pin`, als Aktion bleibt er
    /// verfügbar (U5, `prvEqualizer.Enabled`).
    pub fn set_toggle(&mut self, source: &str, pin: &str, on: bool) {
        self.set_builtin(source, pin, ExprValue::Int(i64::from(on)));
        let k = (key(source), key(pin));
        if !self.toggles.contains(&k) {
            self.toggles.push(k);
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

    /// Entfernt den Wert einer Textanzeige (die Quelle liefert dann keinen Wert).
    pub fn remove_display(&mut self, source: &str, pin: &str) {
        self.display.remove(&(key(source), key(pin)));
    }

    /// Hebt [`RestState::set_action_prefix_unavailable`] auf.
    pub fn remove_action_prefix_unavailable(&mut self, prefix: &str) {
        let k = key(prefix);
        self.unavailable_action_prefixes.retain(|p| *p != k);
    }

    /// Setzt die Position (0…1) eines Schiebereglers an `source.pin`.
    pub fn set_slider(&mut self, source: &str, pin: &str, position: f64) {
        self.sliders.insert((key(source), key(pin)), position);
    }

    /// Cover der Datei der Quelle `source` (W3); `<Quelle>.CoverArt` wird 1.
    pub fn set_cover(&mut self, source: &str, img: std::sync::Arc<jam_render::ScaledImage>) {
        self.covers
            .insert(key(source), crate::playback::CoverArt(img));
        self.set_builtin(source, "CoverArt", ExprValue::Int(1));
    }

    /// Setzt den Inhalt der aktiven Playlist.
    pub fn set_playlist(&mut self, playlist: crate::playback::PlaylistData) {
        self.playlist = Some(playlist);
    }

    /// Registerkarten der Playlists (W5): Namen in der Reihenfolge der Sitzung, aktive Karte.
    pub fn set_playlist_tabs(&mut self, names: Vec<String>, active: usize) {
        self.playlist_tabs = Some((names, active));
    }

    /// Setzt den Inhalt der Musikbibliothek (W2) samt Pins: `MLTable.Count`, `.Duration`,
    /// `.Size`, `.ContentInfo`, `.GroupMode`, `prvMusicLibraryManager.GroupingPresets`.
    pub fn set_library(&mut self, lib: crate::library::LibraryView) {
        self.set_display("MLTable", "Count", TextValue::Number(lib.rows.len() as i64));
        self.set_display(
            "MLTable",
            "Duration",
            TextValue::Time {
                ms: lib.total_ms,
                days: true,
            },
        );
        self.set_display(
            "MLTable",
            "Size",
            TextValue::Text(crate::playback::format_size(lib.total_size)),
        );
        self.set_display(
            "MLTable",
            "ContentInfo",
            TextValue::Text(lib.content_info()),
        );
        self.set_builtin("MLTable", "GroupMode", ExprValue::Int(lib.group_mode));
        self.set_builtin(
            "prvMusicLibraryManager",
            "GroupingPresets",
            ExprValue::Text(lib.grouping.clone()),
        );
        self.set_display(
            "prvMusicLibraryManager",
            "GroupingPresets",
            TextValue::Text(lib.grouping.clone()),
        );
        self.library = Some(lib);
    }

    /// Setzt den Schritt je Mausrad-Raste eines Reglers (Anteil 0…1).
    pub fn set_slider_step(&mut self, source: &str, step: f64) {
        self.steps.insert(key(source), step);
    }

    /// Setzt den Wert eines Objekt-Pins (für alle Objekte).
    pub fn set_object_pin(&mut self, pin: &str, v: ExprValue) {
        self.object.insert(key(pin), v);
    }
}

impl PinSource for RestState {
    fn playlist(&self) -> Option<&crate::playback::PlaylistData> {
        self.playlist.as_ref()
    }

    fn cover(&self, source: &str) -> Option<std::sync::Arc<jam_render::ScaledImage>> {
        self.covers.get(&key(source)).map(|c| c.0.clone())
    }

    fn library(&self) -> Option<&crate::library::LibraryView> {
        self.library.as_ref()
    }

    fn active_tab(&self, source: &str, pin: &str) -> usize {
        if let Some((_, active)) = &self.playlist_tabs {
            if key(source) == "prvplaylistmanager" && key(pin) == "action" {
                return *active;
            }
        }
        match (&self.library, key(source).as_str(), key(pin).as_str()) {
            (Some(l), "prvmusiclibrarymanager", "datasources") => l.source,
            _ => 0,
        }
    }

    fn slider_step(&self, source: &str, _pin: &str) -> f64 {
        self.steps
            .get(&key(source))
            .copied()
            .unwrap_or_else(|| default_slider_step(source))
    }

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

    /// `skin-list-controls.md` §1.1: eine Playlist „Default“ bzw. vier Datenquellen der
    /// Bibliothek (Sprache `english`).
    fn tabs(&self, source: &str, pin: &str) -> Option<Vec<String>> {
        // Playlists der Sitzung (W5)
        if let Some((names, _)) = &self.playlist_tabs {
            if key(source) == "prvplaylistmanager" && key(pin) == "action" && !names.is_empty() {
                return Some(names.clone());
            }
        }
        // Datenquellen des Players (W2, `skin-library.md` §2)
        if let Some(l) = &self.library {
            if key(source) == "prvmusiclibrarymanager" && key(pin) == "datasources" {
                return Some(l.sources.clone());
            }
        }
        let names: &[&str] = match (key(source).as_str(), key(pin).as_str()) {
            ("prvplaylistmanager", "action") => &["Default"],
            ("prvmusiclibrarymanager", "datasources") => {
                &["Local files", "Bookmarks", "My Clouds", "Podcasts"]
            }
            _ => return None,
        };
        Some(names.iter().map(|s| (*s).to_owned()).collect())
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

    /// §10 v0.16: `prvVolume.Action` 0,8 (beobachtet), `prvBalance.Action` 0,5; übrige
    /// Slider-Provider nach `PositionDefault` zwischen `PositionMin` und `PositionMax` des
    /// Katalogs [UNBESTÄTIGT]; Equalizer-Bänder und Vorverstärkung 0 dB in der Mitte
    /// [UNBESTÄTIGT, Rückfrage 125]; Spielposition (nichts geladen) 0.
    fn slider_position(&self, source: &str, pin: &str) -> Option<f64> {
        let (s, p) = (key(source), key(pin));
        if let Some(v) = self.sliders.get(&(s.clone(), p.clone())) {
            return Some(*v);
        }
        if s == "prvequalizer" {
            let band = p
                .strip_prefix("band")
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| n < 20);
            return (band || p == "preamp").then_some(0.5);
        }
        if p != "action" {
            return None;
        }
        // (Min, Max, Default) aus dem Katalog
        let (min, max, def): (f64, f64, f64) = match s.as_str() {
            "prvvolume" => return Some(0.8),
            "prvbalance" => return Some(0.5),
            "prvplayerstate" => return Some(0.0),
            "prvchorus" | "prvecho" | "prvflanger" | "prvreverb" => (0.0, 1.0, 0.0),
            "prvenhancer" => (1.0, 5.0, 1.0),
            "prvpitch" => (-10.0, 10.0, 0.0),
            "prvspeed" => (0.5, 3.0, 1.0),
            // Vorgabe 0,0 liegt unter dem Minimum 0,8: auf das Minimum begrenzt (Rückfrage 125)
            "prvtempo" => (0.8, 3.0, 0.0),
            "prvtruebass" => (0.0, 2.0, 0.0),
            _ => return None,
        };
        Some(((def - min) / (max - min)).clamp(0.0, 1.0))
    }

    /// Aktions-Pins: `ac….Action` eingebauter Aktionen und die als Aktion eingetragenen Pins von
    /// Objekten (`<TabControl>.ScrollUp`/`ScrollDown`, `<SearchEdit>.Cancel`); Wert nach
    /// [`PinSource::action_available`] (v0.15, für andere als `ScrollUp`/`ScrollDown`
    /// [UNBESTÄTIGT]).
    fn action_pin(&self, source: &str, pin: &str, object_class: Option<&str>) -> Option<bool> {
        let is_action = match object_class {
            Some(c) => self
                .unavailable_object_actions
                .contains(&(key(c), key(pin))),
            None => key(pin) == "action" && key(source).starts_with("ac"),
        };
        is_action.then(|| self.action_available(source, pin, object_class))
    }

    /// Eingetragene Werte (z. B. `acPlayerRadioCapture.Action` = 0) entscheiden; Objekt-Aktionen
    /// nach Klasse; alle anderen Aktionen sind verfügbar (§10 v0.5 [UNBESTÄTIGT]).
    fn action_available(&self, source: &str, pin: &str, object_class: Option<&str>) -> bool {
        if self.toggles.contains(&(key(source), key(pin))) {
            return true;
        }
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
