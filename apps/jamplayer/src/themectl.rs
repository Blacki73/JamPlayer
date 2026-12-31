//! BUG-112 (`skin-library.md` §3d): Farbschemata der Skins. Skins schalten Hell, Dunkel und
//! Auto per Skript (`FindResource(…).Set('ID', …)` zwischen `BeginUpdateResources` und
//! `EndUpdateResources`), gesteuert von einem Zähler des Skins (`ThemeController`) und
//! `AIMPMainForm.NightMode`. Jedes Formular (Hauptfenster mit eingebetteten Formularen,
//! Equalizer, Bibliothek, Infobox …) hat eigene Provider und ein eigenes Verzeichnis; hier
//! werden geänderte Zählerpositionen und Verzeichniseinträge an alle übrigen Formulare
//! weitergegeben, danach werden sie neu gezeichnet. Die Positionen der Zähler, die die
//! Bedienung setzt, merkt sich JamPlayer je Skin im Fensterzustand.

use std::collections::BTreeMap;

use jam_skin_engine::SharedChanges;

use super::FormWindow;

/// BUG-137 Nachtrag (a): höchstens so viele Runden für die Mindestgröße bei der Zielgröße.
const MIN_SIZE_ROUNDS: usize = 6;

/// BUG-142 (Antwort 578): Unbestätigte Größenanforderung nach so vielen Takten wiederholen …
const RESIZE_RETRY_TICKS: u32 = 10;
/// … und nach so vielen Takten aufgeben (die Fensterverwaltung setzt eine andere Größe).
const RESIZE_GIVE_UP_TICKS: u32 = 60;

/// Zählerpositionen je Skin (Dateiname klein → Zähler → Position).
pub type SkinCounters = BTreeMap<String, BTreeMap<String, i64>>;

impl FormWindow {
    /// Geteilte Änderungen aller Formulare einsammeln und überall anwenden. Liefert, ob
    /// sich etwas geändert hat (neu zeichnen).
    pub(super) fn sync_shared(&mut self) -> bool {
        let mut all = self.form.take_shared_changes();
        if let Some(e) = self.eq.as_mut() {
            all.extend(e.form.take_shared_changes());
        }
        for p in self.forms.forms_mut() {
            all.extend(p.form.take_shared_changes());
        }
        if all.is_empty() {
            return false;
        }
        self.apply_shared(&all);
        // BUG-137 (`skin-kompatibilitaet.md` §3): Fenster zeigen, Ab-/Andocken per Skript
        let main = jam_skin_format::strip_extension(self.form.name()).to_ascii_lowercase();
        for (form, prop, value) in &all.forms {
            if prop.eq_ignore_ascii_case("Visible") {
                let on = value.eq_ignore_ascii_case("true") || value == "1";
                self.script_form_visible(form, on);
            } else if prop.eq_ignore_ascii_case("Width") || prop.eq_ignore_ascii_case("Height") {
                // Größenwunsch aus einem anderen Fenster an das Hauptfenster
                let is_main =
                    jam_skin_format::strip_extension(form.trim()).to_ascii_lowercase() == main;
                if let (true, Ok(v)) = (is_main, value.parse::<u32>()) {
                    if prop.eq_ignore_ascii_case("Width") {
                        self.form.request_size(Some(v), None);
                    } else {
                        self.form.request_size(None, Some(v));
                    }
                }
            }
        }
        for (form, method) in &all.form_calls {
            self.script_dock(form, method.eq_ignore_ascii_case("Dock"));
        }
        // BUG-142: neues Layout → Mindestgröße prüfen, auch ohne Größenwunsch des Skripts
        if !all.counters.is_empty() || !all.form_calls.is_empty() {
            self.min_check = true;
        }
        if !all.resources.is_empty() {
            // Farbschema: auch die Farben des Filterdialogs (§3d)
            self.filter_set_look();
        }
        if !all.counters.is_empty() {
            if let Some(k) = self.skin_key() {
                let m = self.skin_counters.entry(k).or_default();
                for (n, v) in &all.counters {
                    m.insert(n.clone(), *v);
                }
            }
        }
        true
    }

    /// BUG-137: `FindObject('<Formular>').Set('Visible', …)` für ein Formular mit eigenem
    /// Fenster (eigene Fenster des Skins, Bibliothek); eingebettete erledigt das Formular selbst.
    fn script_form_visible(&mut self, form: &str, on: bool) {
        // BUG-137 Teil 2: Fenster eines per Skript abgedockten Formulars
        if self.set_undock_open(form, on) || self.undock_open(form).is_some() {
            return;
        }
        if let Some(k) = self.skin_window_index(form) {
            self.set_skin_window_open(k, on);
            return;
        }
        let stem = |s: &str| jam_skin_format::strip_extension(s.trim()).to_ascii_lowercase();
        if self
            .forms
            .library
            .as_ref()
            .is_some_and(|p| stem(&p.name) == stem(form))
        {
            self.set_library_open(on);
        }
    }

    /// BUG-137: `Dock`/`Undock` am Formular-Objekt: die ablösbare Playlist über die Mechanik
    /// des Ab-/Andockens per Maus (eigenes Fenster, Größe des Hauptfensters); andere
    /// eingebettete Formulare im Hauptformular (ein eigenes Fenster für sie folgt, BUG-137
    /// Teil 2). Die neue Größe des Hauptfensters gilt beim nächsten Takt.
    pub(super) fn script_dock(&mut self, form: &str, dock: bool) {
        let stem = |s: &str| jam_skin_format::strip_extension(s.trim()).to_ascii_lowercase();
        let is_pl = self
            .pl
            .as_ref()
            .is_some_and(|p| stem(&p.name) == stem(form));
        let r = if is_pl {
            match (dock, self.playlist_detached()) {
                (true, true) => self.dock_playlist(),
                (false, false) => self.detach_playlist(false),
                _ => return,
            }
        } else {
            let done = if dock {
                self.form.dock(form)
            } else {
                self.form.undock(form)
            };
            if !done {
                return;
            }
            // BUG-137 Teil 2: eigenes Fenster (Antwort 570)
            if dock {
                self.undock_closed_by_dock(form);
            } else {
                self.undock_opened(form);
            }
            jam_render::window::Reaction::default()
        };
        if let Some(s) = r.resize {
            self.pending_resize = Some(s);
        }
    }

    /// BUG-137: Größe des Hauptfensters nach einer Layout-Umschaltung per Skript: erst die
    /// des Ab-/Andockens, dann der Wunsch des Skripts (`Width`/`Height` = 1 →
    /// Mindestgröße des neuen Layouts, §3 Nr. 4), begrenzt auf Mindest- und Höchstgröße.
    ///
    /// BUG-142 (`skin-layout.md` §2.2, Mindestgröße als Untergrenze): Nach jeder
    /// Layout-Umschaltung wird das Fenster mindestens auf die Mindestgröße des neuen Layouts
    /// vergrößert, auch wenn das Skript keine Größe setzt (z. B. weil es `WindowState` anders
    /// liest); verkleinert wird nur auf Wunsch des Skripts, maximierte Fenster bleiben.
    ///
    /// BUG-142 (Antwort 578): Verglichen wird mit der Größe, die das Fenstersystem bestätigt
    /// hat, nicht mit der zuletzt gezeichneten (die beim Zeichnen schon auf die neue
    /// Mindestgröße wächst, während das Fenster noch klein ist). Die Anforderung geht immer an
    /// das Hauptfenster und gilt erst mit der Bestätigung als erledigt; bis dahin wird sie
    /// wiederholt.
    pub(super) fn take_script_resize(&mut self) -> Option<jam_render::window::Reaction> {
        if let Some(r) = self.retry_resize() {
            return Some(r);
        }
        // maximiert: Größe bestimmt die Fensterverwaltung
        let check = std::mem::take(&mut self.min_check) && !self.form.is_maximized();
        let current = self.window_size_now();
        if self.form.has_size_request() {
            // erst die Skripte des neuen Layouts (laufen beim Layout) und ihr Ab-/Andocken
            self.form.layout(self.size);
            self.sync_shared();
        }
        let mut size = self.pending_resize.take();
        if let Some((w, h)) = self.form.take_size_request() {
            let (cw, ch) = size.unwrap_or(current);
            let pick = |v: Option<u32>, cur: u32, lo: u32| match v {
                Some(1) => lo,
                Some(v) => v,
                None => cur,
            };
            // BUG-137 Nachtrag (a): die Mindestgröße hängt von der Größe ab (`AutoHide`; Charm
            // `mwNavigation` < 720 → `mwCompactNavigationHost` 48 hoch) – bei der Zielgröße
            // neu berechnen, bis sie sich nicht mehr ändert (wie `jam-theme layout 1 1`)
            let mut want = (cw, ch);
            for _ in 0..MIN_SIZE_ROUNDS {
                self.form.layout(want);
                let min = self.form.min_size();
                let next = super::winlayout::clamp_to(
                    &self.form,
                    (pick(w, cw, min.0), pick(h, ch, min.1)),
                );
                if next == want {
                    break;
                }
                want = next;
            }
            self.form.layout(want);
            size = Some(want);
        }
        if check || size.is_some() {
            size = Some(self.grown_to_min(size.unwrap_or(current)));
            // BUG-142: Entscheidung nachvollziehbar (Rückfrage 578)
            if super::debug_enabled() {
                eprintln!(
                    "JamPlayer: Layout-Größe: Fenster {:?} (gezeichnet {:?}), Mindestgröße {:?}, \
                     neu {:?} ({})",
                    current,
                    self.size,
                    self.form.min_size(),
                    size,
                    self.form.window_state_name()
                );
            }
        }
        let s = size.filter(|&s| s != current)?;
        if self.confirmed_size.is_some() {
            self.resize_wait = Some((s, 0));
        }
        Some(jam_render::window::Reaction {
            resize: Some(s),
            redraw: true,
            ..jam_render::window::Reaction::default()
        })
    }

    /// BUG-142: Größe des Hauptfensters laut Fenstersystem (ohne Fensterschicht die zuletzt
    /// gezeichnete).
    pub(super) fn window_size_now(&self) -> (u32, u32) {
        self.confirmed_size.unwrap_or(self.size)
    }

    /// BUG-142: Wartet eine Größenanforderung auf die Bestätigung? Bestätigt → erledigt;
    /// sonst alle [`RESIZE_RETRY_TICKS`] Takte erneut anfordern, nach
    /// [`RESIZE_GIVE_UP_TICKS`] aufgeben.
    fn retry_resize(&mut self) -> Option<jam_render::window::Reaction> {
        let (want, n) = self.resize_wait?;
        if self.confirmed_size.is_none_or(|c| c == want) {
            self.resize_wait = None;
            return None;
        }
        let n = n + 1;
        if n >= RESIZE_GIVE_UP_TICKS {
            self.resize_wait = None;
            if super::debug_enabled() {
                eprintln!(
                    "JamPlayer: Fenstergröße {want:?} nicht bestätigt (Fenster {:?}), aufgegeben",
                    self.confirmed_size
                );
            }
            return None;
        }
        self.resize_wait = Some((want, n));
        (n % RESIZE_RETRY_TICKS == 0).then(|| jam_render::window::Reaction {
            resize: Some(want),
            redraw: true,
            ..jam_render::window::Reaction::default()
        })
    }

    /// BUG-142: `size`, vergrößert auf die Mindestgröße des Formulars bei dieser Größe (neu
    /// angeordnet, bis sie sich nicht mehr ändert; `AutoHide` hängt an der Größe); ordnet das
    /// Formular für das Ergebnis an.
    fn grown_to_min(&mut self, size: (u32, u32)) -> (u32, u32) {
        let mut want = size;
        for _ in 0..MIN_SIZE_ROUNDS {
            self.form.layout(want);
            let next = super::winlayout::clamp_to(&self.form, want);
            if next == want {
                break;
            }
            want = next;
        }
        self.form.layout(want);
        want
    }

    fn apply_shared(&mut self, c: &SharedChanges) {
        self.form.apply_shared_changes(c);
        if let Some(e) = self.eq.as_mut() {
            if e.form.apply_shared_changes(c) {
                e.generation += 1;
            }
        }
        for p in self.forms.forms_mut() {
            if p.form.apply_shared_changes(c) {
                p.generation += 1;
            }
        }
        if let Some(p) = self.pl.as_mut() {
            p.generation += 1;
        }
        self.undock_touch();
    }

    /// Gemerkte Zähler des geladenen Skins setzen (Start, Skinwechsel).
    pub(super) fn restore_skin_counters(&mut self) {
        let Some(m) = self.skin_key().and_then(|k| self.skin_counters.get(&k)) else {
            return;
        };
        let c = SharedChanges {
            counters: m.iter().map(|(n, v)| (n.clone(), *v)).collect(),
            ..SharedChanges::default()
        };
        self.apply_shared(&c);
    }

    /// Gemerkte Zähler mit dem jetzigen Stand des geladenen Skins (zum Speichern).
    pub(super) fn skin_counters_now(&self) -> SkinCounters {
        let mut all = self.skin_counters.clone();
        if let Some(k) = self.skin_key() {
            let now = self.form.counter_positions();
            if !now.is_empty() {
                let m = all.entry(k).or_default();
                for (n, v) in now {
                    m.insert(n, v);
                }
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::super::MAIN_FORM;
    use super::*;
    use jam_render::window::WindowContent;
    use jam_skin_format::script::{source, write_fsxml};
    use jam_skin_format::xml::{write_sxml, Element};
    use jam_skin_format::{Resource, ResourceKind, Skin};

    const LIGHT: u32 = 0xFFEE_DDCC;
    const DARK: u32 = 0xFF22_3344;
    /// BUG-114 (wie M5): Schrift und Grund des Menüs je Farbschema
    const MENU_FONT_LIGHT: u32 = 0xFF32_3232;
    const MENU_FONT_DARK: u32 = 0xFFEB_EBEB;
    const MENU_BG_LIGHT: u32 = 0xFFF4_F4F4;
    const MENU_BG_DARK: u32 = 0xFF2B_2B2B;
    /// BUG-115: Fläche, die `opt.Active` zeigt
    const MARK: u32 = 0xFFCC_1122;
    const SCRIPT: &str = "
procedure Execute(var State: Integer);
var s: string;
begin
  if State = 1 then s := 'Dark' else s := 'Light';
  BeginUpdateResources;
  FindResource('Test.Color.Bg').Set('ID', 'Test.Color.Bg.' + s);
  FindResource('Skin.Color.ContextMenu').Set('ID', 'Skin.Color.ContextMenu.' + s);
  FindResource('Skin.Color.Menu.Item').Set('ID', 'Skin.Color.Menu.Item.' + s);
  EndUpdateResources;
end;";

    /// BUG-129: wie Charm `ThemeAppearanceSwitcher` – Elemente anderer Formulare über
    /// `FindObject` setzen (`OptBg` liegt im Fenster `opt`, `Bg` im Hauptfenster).
    const APPEARANCE_SCRIPT: &str = "
procedure Execute(Sender, Arguments: TComponent);
begin
  FindObject('OptBg').Set('Visible', False);
  FindObject('Bg').Set('Visible', False);
end;";

    /// BUG-129 Rest (K11): Farben von Layout-Elementen anderer Formulare – geladen (`OptBox`
    /// im Fenster `opt`) und nicht geladen (`LooseBox` im Formular `loose` ohne Fenster).
    const TOOLBAR_SCRIPT: &str = "
procedure Execute(Sender, Arguments: TComponent);
begin
  FindObject('OptBox').Set('Color.ID', 'Test.Color.Mark');
  FindObject('LooseBox').Set('Color.ID', 'Test.Color.Mark');
end;";

    fn prop(name: &str, value: &str) -> Element {
        Element::new("property")
            .attr("name", name)
            .attr("value", value)
    }

    fn nested(name: &str, children: Vec<Element>) -> Element {
        let mut p = Element::new("property").attr("name", name);
        p.children = children;
        p
    }

    fn link(source: &str, pin: &str, target: &str) -> Element {
        Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target)
    }

    fn provider(name: &str, class: &str, list: &[(&str, &str)], inputs: Vec<Element>) -> Element {
        let mut p = Element::new("properties");
        p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
        if !inputs.is_empty() {
            p.children.push(nested("Bindings", inputs));
        }
        Element::new("provider")
            .attr("name", name)
            .attr("class", class)
            .child(p)
    }

    fn color(id: &str, kind: &str, v: &str) -> Element {
        Element::new("item")
            .child(prop("ID", id))
            .child(prop("ResourceClassName", "TACLResourceColor"))
            .child(nested("Resource", vec![prop(kind, v)]))
    }

    /// Eigener Muster-Skin: Farbschema-Kette (siehe `theme_b112.rs` der Engine), Hauptformular
    /// mit einer Fläche in `Test.Color.Bg`.
    fn theme_skin() -> Skin {
        let mut res = Element::new("resources");
        res.children = vec![
            color("Test.Color.Bg", "ID", "Test.Color.Bg.Light"),
            color("Test.Color.Bg.Light", "Value", &LIGHT.to_string()),
            color("Test.Color.Bg.Dark", "Value", &DARK.to_string()),
            color("Test.Color.Mark", "Value", &MARK.to_string()),
            // BUG-114: wie M5 – Schrift mit eigener (weißer) Farbe, `ColorID` hat Vorrang
            color(
                "Skin.Color.ContextMenu",
                "ID",
                "Skin.Color.ContextMenu.Light",
            ),
            color(
                "Skin.Color.ContextMenu.Light",
                "Value",
                &MENU_FONT_LIGHT.to_string(),
            ),
            color(
                "Skin.Color.ContextMenu.Dark",
                "Value",
                &MENU_FONT_DARK.to_string(),
            ),
            color("Skin.Color.Menu.Item", "ID", "Skin.Color.Menu.Item.Light"),
            color(
                "Skin.Color.Menu.Item.Light",
                "Value",
                &MENU_BG_LIGHT.to_string(),
            ),
            color(
                "Skin.Color.Menu.Item.Dark",
                "Value",
                &MENU_BG_DARK.to_string(),
            ),
            Element::new("item")
                .child(prop("ID", "Test.Font.Menu"))
                .child(prop("ResourceClassName", "TACLResourceFont"))
                .child(nested(
                    "Resource",
                    vec![prop("Height", "14"), prop("Color", "4294967295")],
                )),
        ];
        let menu = Element::new("menu")
            .child(nested(
                "Font",
                vec![
                    prop("ID", "Test.Font.Menu"),
                    prop("ColorID", "Skin.Color.ContextMenu"),
                ],
            ))
            .child(nested(
                "ColorItem",
                vec![prop("ID", "Skin.Color.Menu.Item")],
            ))
            .child(prop("CornerRadius", "6"));
        let mut providers = Element::new("providers");
        providers.children = vec![
            provider(
                "ThemeController",
                "LogicalOperatorCounter",
                &[("Module", "3")],
                vec![],
            ),
            provider(
                "ThemeSwitcherHelper",
                "LogicalOperatorCommutator",
                &[("Expression", "If(Value1=0, Value2, Value1=2)")],
                vec![
                    link("ThemeController", "Position", "Value1"),
                    link("AIMPMainForm", "NightMode", "Value2"),
                ],
            ),
            provider(
                "ThemeSwitcher",
                "ScriptableOperatorCounter",
                &[("Module", "2"), ("Script", "ThemeSwitcher")],
                vec![link("ThemeSwitcherHelper", "Result", "Position")],
            ),
            provider("SMB", "LogicalOperatorCounter", &[("Module", "2")], vec![]),
            // BUG-129: Skript eines Schema-Providers, das Elemente anderer Fenster setzt
            provider(
                "AppearanceSwitcher",
                "ScriptableEventHandler",
                &[("Script", "sAppearance")],
                vec![],
            ),
            provider(
                "ToolbarColorer",
                "ScriptableEventHandler",
                &[("Script", "sToolbars")],
                vec![],
            ),
            theme_menu(),
        ];
        let schema = Element::new("skin")
            .child(Element::new("properties").child(res).child(menu))
            .child(providers)
            .child(
                Element::new("forms")
                    .child(Element::new("form").attr("name", MAIN_FORM))
                    // BUG-115: eigenes Formular mit `master` und eigener Layoutdatei
                    .child(
                        Element::new("form")
                            .attr("name", "opt")
                            .attr("master", MAIN_FORM)
                            .child(
                                Element::new("properties")
                                    .child(prop("InitialSize", "80,50"))
                                    .child(prop("SizeMinimal", "80,50"))
                                    .child(prop("DisplayName", "Skin Settings"))
                                    .child(prop("RegisterInMenu", "True"))
                                    .child(prop("CaptionAreaHeight", "20"))
                                    // BUG-116: beim ersten Start verborgen
                                    .child(prop("InitialVisible", "False")),
                            ),
                    ),
            );
        let panel = Element::new("control")
            .attr("class", "Panel")
            .attr("name", "Bg")
            .child(
                Element::new("properties")
                    .child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,0,0")
                            .attr("margins", "0,0,0,0")
                            .attr("Size", "100,60"),
                    )
                    .child(nested("Color", vec![prop("ID", "Test.Color.Bg")])),
            );
        let main = Element::new("layout")
            .child(
                Element::new("properties")
                    .child(prop("InitialSize", "100,60"))
                    .child(prop("SizeMinimal", "100,60")),
            )
            .child(
                Element::new("controls")
                    .child(panel)
                    .child(theme_button())
                    .child(button("BOpt", (20, 0, 20, 20), "opt", "Visible"))
                    .child(active_mark()),
            );
        let mut s = Skin::new(None);
        // BUG-129 Rest: Formular ohne Eintrag in `forms` (wird nie geladen)
        let loose = Element::new("layout").child(Element::new("items").child(container(
            "LooseBox",
            "LayoutContainer",
            vec![prop("Alignment", "laClient")],
        )));
        for (name, d) in [
            ("Schema", schema),
            (MAIN_FORM, main),
            ("opt", opt_form()),
            ("loose", loose),
        ] {
            s.resources.push(Resource {
                kind: ResourceKind::Layout,
                name: name.into(),
                data: write_sxml(&d).unwrap(),
            });
        }
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: "ThemeSwitcher".into(),
            data: write_fsxml(&source::compile(SCRIPT).unwrap()).unwrap(),
        });
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: "sAppearance".into(),
            data: write_fsxml(&source::compile(APPEARANCE_SCRIPT).unwrap()).unwrap(),
        });
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: "sToolbars".into(),
            data: write_fsxml(&source::compile(TOOLBAR_SCRIPT).unwrap()).unwrap(),
        });
        s
    }

    fn place(x: i32, y: i32, w: i32, h: i32) -> Element {
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}"))
    }

    /// Knopf mit `Action` an `<src>.<pin>`.
    fn button(name: &str, (x, y, w, h): (i32, i32, i32, i32), src: &str, pin: &str) -> Element {
        Element::new("control")
            .attr("class", "Button")
            .attr("name", name)
            .child(
                Element::new("properties")
                    .child(place(x, y, w, h))
                    .child(nested("Bindings", vec![link(src, pin, "Action")])),
            )
    }

    /// BUG-115: Fläche 20 × 20 bei (70, 40), sichtbar nach `opt.Active`.
    fn active_mark() -> Element {
        Element::new("control")
            .attr("class", "Panel")
            .attr("name", "ActMark")
            .child(
                Element::new("properties")
                    .child(place(70, 40, 20, 20))
                    .child(nested("Color", vec![prop("ID", "Test.Color.Mark")]))
                    .child(nested(
                        "Bindings",
                        vec![link("opt", "Active", "Visibility")],
                    )),
            )
    }

    /// BUG-115: eigenes Formular `opt` (80 × 50) mit Fläche in `Test.Color.Bg`, Schließen-Knopf
    /// `opt.Visible` oben links; Eigenschaften (Größe, „Skin Settings“ im Fenstermenü) im
    /// Schema.
    fn opt_form() -> Element {
        let panel = Element::new("control")
            .attr("class", "Panel")
            .attr("name", "OptBg")
            .child(
                Element::new("properties")
                    .child(place(0, 0, 80, 50))
                    .child(nested("Color", vec![prop("ID", "Test.Color.Bg")])),
            );
        Element::new("layout")
            .child(Element::new("controls").child(panel).child(button(
                "OptClose",
                (0, 0, 10, 10),
                "opt",
                "Visible",
            )))
            .child(Element::new("items").child(opt_scroll()).child(container(
                "OptBox",
                "LayoutContainer",
                vec![
                    prop("Alignment", "laBottom"),
                    prop("SizeMinimal", "0,0"),
                    nested("Color", vec![prop("ID", "Test.Color.Bg")]),
                ],
            )))
    }

    fn container(name: &str, class: &str, props: Vec<Element>) -> Element {
        let mut p = Element::new("properties");
        p.children = props;
        Element::new("item")
            .attr("class", class)
            .attr("name", name)
            .child(p)
    }

    /// BUG-118 (wie M5 „Skin Settings“): `LayoutContainer31` (unter der Kopfzeile 10) ›
    /// `LayoutScrollView` › `LayoutContainer17` (`laTop`, 0,60) bzw. `LayoutContainer33`
    /// (0,60) › `Panel` (volle Breite, 60 hoch) › Radioknopf (`anchors` 0,0,1,1, rechts 7,
    /// 26 × 26) mit `Accessibility` `Value <> N`, `Action` `N`, `State` `Value = N` an
    /// `ThemeController.Position` (N = 2 bzw. 1), daneben die Beschriftung als `Button` nur
    /// mit `Accessibility`; rechts die Leiste an `OptScroll.ScrollBarVert`. Inhalt 120 hoch in
    /// einer Ansicht von 40.
    fn opt_scroll() -> Element {
        let radio = |name: &str, v: i64| {
            let b = |pin: &str, expr: String| {
                link("ThemeController", "Position", pin).attr("Expression", expr)
            };
            Element::new("control")
                .attr("class", "Button")
                .attr("name", name)
                .child(
                    Element::new("properties")
                        .child(
                            Element::new("property")
                                .attr("name", "PlaceInfo")
                                .attr("anchors", "0,0,1,1")
                                // wie M5 (185,36,7,7 in einem 218 × 69 großen Panel): links
                                // + Breite + rechts = Breite des Panels (74 × 60)
                                .attr("margins", "41,4,7,30")
                                .attr("Size", "26,26"),
                        )
                        .child(prop("Skin", "Skin.TextureEx.Skinopt"))
                        .child(nested(
                            "Bindings",
                            vec![
                                b("Accessibility", format!("Value <> {v}")),
                                b("Action", v.to_string()),
                                b("State", format!("Value = {v}")),
                            ],
                        )),
                )
        };
        let label = |name: &str, v: i64| {
            Element::new("control")
                .attr("class", "Button")
                .attr("name", name)
                .child(
                    Element::new("properties")
                        .child(place(2, 2, 30, 20))
                        .child(prop("Caption", name))
                        .child(nested(
                            "Bindings",
                            vec![link("ThemeController", "Position", "Accessibility")
                                .attr("Expression", format!("Value <> {v}"))],
                        )),
                )
        };
        let block = |name: &str, v: i64| {
            let panel = Element::new("control")
                .attr("class", "Panel")
                .attr("name", format!("{name}Panel"))
                .child(
                    Element::new("properties").child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,1,0")
                            .attr("margins", "0,0,0,0")
                            .attr("Size", "60,60"),
                    ),
                )
                .child(
                    Element::new("controls")
                        .child(radio(&format!("{name}Radio"), v))
                        .child(label(&format!("{name}Label"), v)),
                );
            let mut c = container(
                name,
                "LayoutContainer",
                vec![prop("Alignment", "laTop"), prop("SizeMinimal", "0,60")],
            );
            c.children.push(Element::new("controls").child(panel));
            c
        };
        let mut view = container(
            "OptScroll",
            "LayoutScrollView",
            vec![prop("Alignment", "laClient")],
        );
        view.children.push(
            Element::new("items")
                .child(block("LayoutContainer17", 2))
                .child(block("LayoutContainer33", 1)),
        );
        let mut bar = container(
            "OptBar",
            "LayoutContainer",
            vec![prop("Alignment", "laRight"), prop("SizeMinimal", "6,0")],
        );
        bar.children.push(
            Element::new("controls").child(
                Element::new("control")
                    .attr("class", "ScrollBar")
                    .attr("name", "OptScrollBar")
                    .child(
                        Element::new("properties")
                            .child(place(0, 0, 6, 40))
                            .child(nested(
                                "Bindings",
                                vec![link("OptScroll", "ScrollBarVert", "Action")],
                            )),
                    ),
            ),
        );
        let mut c31 = container(
            "LayoutContainer31",
            "LayoutContainer",
            vec![
                prop("Alignment", "laClient"),
                prop("AlignmentMargins", "0,10,0,0"),
            ],
        );
        c31.children
            .push(Element::new("items").child(bar).child(view));
        c31
    }

    /// Antwort 548 und BUG-114 (wie M5): `ThemeSwitcherMenu` mit „(Auto)“, „Light“, „Dark“,
    /// Trennlinie und Häkchen-Eintrag „Show more button“ am Zähler `SMB`.
    fn theme_menu() -> Element {
        let item = |name: &str, caption: &str, v: i64| {
            let action =
                link("ThemeController", "Position", "Action").attr("Expression", v.to_string());
            let state = link("ThemeController", "Position", "State")
                .attr("Expression", format!("Value = {v}"));
            Element::new("item").attr("name", name).child(
                Element::new("properties")
                    .child(prop("Caption", caption))
                    .child(prop("RadioItem", "True"))
                    .child(prop("RadioGroupIndex", "0"))
                    .child(nested("Bindings", vec![action, state])),
            )
        };
        let mut items = Element::new("items");
        let smb = Element::new("item").attr("name", "ItemSMB").child(
            Element::new("properties")
                .child(prop("Caption", "Show more button"))
                .child(nested(
                    "Bindings",
                    vec![
                        link("SMB", "Position", "Action").attr("Expression", "(Value + 1) mod 2"),
                        link("SMB", "Position", "State"),
                    ],
                )),
        );
        let sep = Element::new("item")
            .attr("name", "ItemSep")
            .child(Element::new("properties").child(prop("Caption", "-")));
        items.children = vec![
            item("ItemAuto", "(Auto)", 0),
            item("ItemLight", "Light", 1),
            item("ItemDark", "Dark", 2),
            sep,
            smb,
        ];
        provider("ThemeSwitcherMenu", "CustomContextMenu", &[], vec![]).child(items)
    }

    /// Knopf 20 × 20 oben links: Linksklick `acTest`, Kontextmenü `ThemeSwitcherMenu`.
    fn theme_button() -> Element {
        Element::new("control")
            .attr("class", "Button")
            .attr("name", "BTheme")
            .child(
                Element::new("properties")
                    .child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,0,0")
                            .attr("margins", "0,0,0,0")
                            .attr("Size", "20,20"),
                    )
                    .child(nested(
                        "Bindings",
                        vec![
                            link("acTest", "Action", "Action"),
                            link("ThemeSwitcherMenu", "ContextMenu", "ContextMenu"),
                        ],
                    )),
            )
    }

    fn pixel(w: &mut FormWindow) -> u32 {
        let s = w.render((100, 60)).unwrap();
        let rgba = s.to_rgba();
        let k = (30 * s.width() as usize + 50) * 4;
        0xFF00_0000
            | u32::from(rgba[k]) << 16
            | u32::from(rgba[k + 1]) << 8
            | u32::from(rgba[k + 2])
    }

    /// BUG-112: Wahl „Dunkel“ (Position 2) wird je Skin gemerkt und beim nächsten Start vor
    /// dem Zeichnen wiederhergestellt; ein anderer Skin hat seinen eigenen Stand.
    #[test]
    fn theme_position_saved_per_skin() {
        let skin = theme_skin();
        let path = std::path::Path::new("/nirgends/Farben.jamps");
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(path, None);
        assert_eq!(pixel(&mut w), LIGHT);
        assert!(w.form.write_pin(
            "ThemeController",
            "Position",
            &jam_skin_engine::ExprValue::Int(2)
        ));
        w.update();
        assert_eq!(pixel(&mut w), DARK);
        let l = w.window_layout();
        assert_eq!(
            l.skin_counters
                .get("farben.jamps")
                .and_then(|m| m.get("ThemeController")),
            Some(&2)
        );
        let mut again = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        again.set_skin(path, None);
        again.restore_layout(&l);
        assert_eq!(pixel(&mut again), DARK);
        // anderer Skin: kein gemerkter Stand
        let mut other = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        other.set_skin(std::path::Path::new("/nirgends/anders.jamps"), None);
        other.restore_layout(&l);
        assert_eq!(pixel(&mut other), LIGHT);
    }

    /// Antwort 548: Rechtsklick auf den Knopf öffnet das Farbschema-Menü des Skins (nicht das
    /// Hauptmenü); „Dark“ färbt um und wird je Skin gemerkt, der Haken wandert mit.
    #[test]
    fn theme_menu_from_button_context() {
        use jam_render::window::{PointerButton as MouseButton, PointerEvent};
        use jam_skin_engine::menu::Mark;
        let skin = theme_skin();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/Farben.jamps"), None);
        assert_eq!(pixel(&mut w), LIGHT);
        w.pointer(PointerEvent::Moved(5, 5));
        w.pointer(PointerEvent::Pressed(5, 5, MouseButton::Right));
        w.pointer(PointerEvent::Released(5, 5, MouseButton::Right));
        let (req, from) = w.menu_request.expect("Menü des Knopfs");
        assert_eq!(from, None);
        let items = w.menu_items(req);
        let texts: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["(Auto)", "Light", "Dark", "", "Show more button"]);
        assert!(items[0].mark == Mark::Radio);
        assert!(items[2].mark == Mark::None);
        assert!(items[3].separator);
        assert!(
            items[4].mark == Mark::None,
            "Häkchen-Eintrag, nicht angehakt"
        );
        let r = w.run_menu_command(&items[2].id);
        assert!(r.redraw);
        assert_eq!(pixel(&mut w), DARK);
        assert_eq!(
            w.skin_counters_now()
                .get("farben.jamps")
                .and_then(|m| m.get("ThemeController")),
            Some(&2)
        );
        // wieder geöffnet: „Dark“ angehakt
        w.menu_request = None;
        w.pointer(PointerEvent::Pressed(5, 5, MouseButton::Right));
        w.pointer(PointerEvent::Released(5, 5, MouseButton::Right));
        let (req, _) = w.menu_request.expect("Menü");
        let items = w.menu_items(req);
        assert!(items[2].mark == Mark::Radio);
    }

    const ENV: jam_render::window::PopupEnv = jam_render::window::PopupEnv {
        origin: (100, 100),
        screen: (0, 0, 1000, 800),
        positions: true,
        pointer: None,
    };

    fn argb(rgba: &[u8], k: usize) -> u32 {
        u32::from(rgba[k + 3]) << 24
            | u32::from(rgba[k]) << 16
            | u32::from(rgba[k + 1]) << 8
            | u32::from(rgba[k + 2])
    }

    /// Häufigste deckende Farbe (Grund) und die am weitesten davon entfernte (Schrift) des
    /// ersten Menüfensters; dazu die Deckkraft der Ecke oben links.
    fn menu_colors(w: &mut FormWindow) -> (u32, u32, u8) {
        let s = w.render_popup(0).expect("Menübild");
        let rgba = s.to_rgba();
        let mut count: std::collections::HashMap<u32, usize> = Default::default();
        for k in (0..rgba.len()).step_by(4) {
            if rgba[k + 3] == 255 {
                *count.entry(argb(&rgba, k)).or_default() += 1;
            }
        }
        let bg = count
            .iter()
            .max_by_key(|(_, n)| **n)
            .map(|(c, _)| *c)
            .unwrap();
        let dist = |a: u32, b: u32| {
            (0..3)
                .map(|i| ((a >> (8 * i)) & 0xFF).abs_diff((b >> (8 * i)) & 0xFF))
                .sum::<u32>()
        };
        // Schrift: Farbe mit größtem Abstand unter den Pixeln des ersten Eintrags (ohne Rand)
        let (sw, _) = (s.width() as usize, s.height());
        let mut text = bg;
        for y in 4..20usize {
            for x in 4..sw - 4 {
                let c = argb(&rgba, (y * sw + x) * 4);
                if c >> 24 == 0xFF && dist(c, bg) > dist(text, bg) {
                    text = c;
                }
            }
        }
        (bg, text, rgba[3])
    }

    fn near(a: u32, b: u32) -> bool {
        (0..3).all(|i| ((a >> (8 * i)) & 0xFF).abs_diff((b >> (8 * i)) & 0xFF) <= 24)
    }

    fn open_theme_menu(w: &mut FormWindow) -> Vec<jam_skin_engine::menu::MenuItem> {
        use jam_render::window::{PointerButton as MouseButton, PointerEvent};
        w.menu = None;
        w.menu_request = None;
        w.pointer(PointerEvent::Moved(5, 5));
        w.pointer(PointerEvent::Pressed(5, 5, MouseButton::Right));
        w.pointer(PointerEvent::Released(5, 5, MouseButton::Right));
        let (req, _) = w.menu_request.expect("Menü des Knopfs");
        let items = w.menu_items(req);
        assert_eq!(w.popups(&ENV).len(), 1);
        items
    }

    /// BUG-114 (`skin-library.md` §3d „Menüstil“, „Einträge“): Das Farbschema-Menü wird mit
    /// dem Stil `<menu>` des Skins gezeichnet, frisch bei jedem Öffnen: `ColorID` der Schrift
    /// vor ihrer eigenen Farbe, Grund aus `ColorItem`, runde Ecken. Hell dunkle Schrift auf
    /// hellem Grund, dunkel umgekehrt (vorher weiß auf weiß). Trennlinie „-“, Häkchen-Eintrag
    /// am Zähler `SMB` mit `(Value + 1) mod 2`. Das Hauptmenü nutzt denselben Stil.
    #[test]
    fn theme_menu_drawn_with_skin_menu_style() {
        use jam_skin_engine::menu::Mark;
        use jam_skin_engine::{MenuRequest, PopupMenu};
        let skin = theme_skin();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/Farben.jamps"), None);
        pixel(&mut w);
        open_theme_menu(&mut w);
        let (bg, text, corner) = menu_colors(&mut w);
        assert_eq!(bg, MENU_BG_LIGHT, "heller Grund");
        assert!(near(text, MENU_FONT_LIGHT), "dunkle Schrift: {text:08X}");
        assert_eq!(corner, 0, "runde Ecke");
        // „Dark“ wählen: beim nächsten Öffnen dunkler Grund, helle Schrift
        let items = open_theme_menu(&mut w);
        w.menu = None;
        assert!(w.run_menu_command(&items[2].id).redraw);
        assert_eq!(pixel(&mut w), DARK);
        open_theme_menu(&mut w);
        let (bg, text, _) = menu_colors(&mut w);
        assert_eq!(bg, MENU_BG_DARK, "dunkler Grund");
        assert!(near(text, MENU_FONT_DARK), "helle Schrift: {text:08X}");
        // Hauptmenü im selben Stil
        w.menu = None;
        w.menu_request = Some((MenuRequest::Button(PopupMenu::Main, 0, 20), None));
        assert_eq!(w.popups(&ENV).len(), 1);
        let (bg, text, _) = menu_colors(&mut w);
        assert_eq!(bg, MENU_BG_DARK, "Hauptmenü: dunkler Grund");
        assert!(near(text, MENU_FONT_DARK), "Hauptmenü: {text:08X}");
        // Häkchen-Eintrag schaltet um
        let items = open_theme_menu(&mut w);
        w.menu = None;
        assert!(items[4].mark == Mark::None);
        w.run_menu_command(&items[4].id);
        let items = open_theme_menu(&mut w);
        assert!(items[4].mark == Mark::Check, "angehakt");
        w.menu = None;
        w.run_menu_command(&items[4].id);
        let items = open_theme_menu(&mut w);
        assert!(items[4].mark == Mark::None, "wieder aus");
    }

    fn pixel_at(s: &jam_render::Surface, x: usize, y: usize) -> u32 {
        let rgba = s.to_rgba();
        argb(&rgba, (y * s.width() as usize + x) * 4)
    }

    /// BUG-115 (`skin-data-providers.md` „Eigene Formulare des Skins als Fenster“): Knopf
    /// `opt.Visible` öffnet das eigene Formular als Fenster mittig über dem Hauptfenster,
    /// sein Schließen-Knopf schließt es, erneut geöffnet liegt es an derselben Stelle.
    /// `opt.Active` zeigt die Fläche nur bei offenem Fenster; ein Farbschema-Wechsel wirkt
    /// auch im Zusatzfenster; Eintrag „Skin Settings“ im Hauptmenü; Sichtbarkeit und Lage je
    /// Skin gemerkt, beim ersten Start verborgen.
    #[test]
    fn skin_owned_form_as_window() {
        use super::super::skinforms::key_of;
        use jam_render::window::{PointerButton as MouseButton, PointerEvent};
        let skin = theme_skin();
        let path = std::path::Path::new("/nirgends/Farben.jamps");
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(path, None);
        w.moved((300, 200));
        w.update();
        let click = |w: &mut FormWindow, x: i32, y: i32| {
            w.pointer(PointerEvent::Moved(x, y));
            w.pointer(PointerEvent::Pressed(x, y, MouseButton::Left));
            w.pointer(PointerEvent::Released(x, y, MouseButton::Left));
        };
        let mark = |w: &mut FormWindow| {
            let s = w.render((100, 60)).unwrap();
            pixel_at(&s, 80, 50)
        };
        // erster Start: verborgen (`InitialVisible` = False)
        assert!(w.extra_windows(&ENV).iter().all(|e| e.key != key_of(0)));
        assert_eq!(mark(&mut w), LIGHT, "opt.Active = 0");
        click(&mut w, 30, 10);
        let specs = w.extra_windows(&ENV);
        let e = specs
            .iter()
            .find(|e| e.key == key_of(0))
            .expect("Fenster opt");
        assert_eq!(e.size, (80, 50));
        assert_eq!(
            e.pos,
            Some((300 + 10, 200 + 5)),
            "mittig über dem Hauptfenster"
        );
        assert!(e.title.starts_with("Skin Settings"));
        assert_eq!(mark(&mut w), MARK, "opt.Active = 1");
        let s = w.render_extra(key_of(0), (80, 50)).unwrap();
        assert_eq!(pixel_at(&s, 40, 30), LIGHT);
        // Farbschema „Dark“ wirkt auch im Zusatzfenster
        assert!(w.form.write_pin(
            "ThemeController",
            "Position",
            &jam_skin_engine::ExprValue::Int(2)
        ));
        w.update();
        let s = w.render_extra(key_of(0), (80, 50)).unwrap();
        assert_eq!(pixel_at(&s, 40, 30), DARK, "Farbschema im Zusatzfenster");
        // verschoben, mit dem eigenen Knopf geschlossen, wieder geöffnet: gleiche Lage
        w.extra_moved(key_of(0), (50, 60));
        w.extra_pointer(key_of(0), PointerEvent::Moved(5, 5));
        w.extra_pointer(key_of(0), PointerEvent::Pressed(5, 5, MouseButton::Left));
        w.extra_pointer(key_of(0), PointerEvent::Released(5, 5, MouseButton::Left));
        assert!(w.extra_windows(&ENV).iter().all(|e| e.key != key_of(0)));
        assert_eq!(mark(&mut w), DARK, "opt.Active = 0");
        click(&mut w, 30, 10);
        let specs = w.extra_windows(&ENV);
        let e = specs.iter().find(|e| e.key == key_of(0)).unwrap();
        assert_eq!(e.pos, Some((50, 60)));
        // Hauptmenü: „Skin Settings“ mit Haken; schließt das Fenster
        let items = w.main_menu();
        let it = items
            .iter()
            .find(|i| i.text == "Skin Settings")
            .expect("Menüeintrag");
        assert!(it.mark == jam_skin_engine::menu::Mark::Check);
        let id = it.id.clone();
        let l = w.window_layout();
        w.run_menu_command(&id);
        assert!(w.extra_windows(&ENV).iter().all(|e| e.key != key_of(0)));
        // je Skin gemerkt: offen an (50, 60)
        let saved = l
            .skin_windows
            .get("farben.jamps")
            .and_then(|m| m.get("opt"));
        assert_eq!(
            saved,
            Some(&jam_session::state::SkinWindow {
                size: None,
                open: true,
                pos: Some((50, 60))
            })
        );
        let mut again = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        again.set_skin(path, None);
        again.restore_layout(&l);
        let specs = again.extra_windows(&ENV);
        assert_eq!(
            specs
                .iter()
                .find(|e| e.key == key_of(0))
                .and_then(|e| e.pos),
            Some((50, 60))
        );
        // anderer Skin: verborgen
        let mut other = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        other.set_skin(std::path::Path::new("/nirgends/anders.jamps"), None);
        other.restore_layout(&l);
        assert!(other.extra_windows(&ENV).iter().all(|e| e.key != key_of(0)));
        assert!(
            w.commands.unknown().is_empty(),
            "{:?}",
            w.commands.unknown()
        );
    }

    /// BUG-118: Mitte des Elements `name` im Formular `f`.
    fn centre(f: &jam_skin_engine::Form, name: &str) -> (i32, i32) {
        let r = f.find(name).unwrap_or_else(|| panic!("{name}")).rect;
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    /// BUG-118 (M5 „Skin Settings“): Radioknöpfe in einem `LayoutScrollView` des eigenen
    /// Fensters reagieren auf Klicks (Aktion schreibt `ThemeController.Position`, der Knopf
    /// sperrt sich danach über `Accessibility`); nach dem Rollen liegt der Treffer an der
    /// verschobenen Stelle, die alte Stelle trifft den Knopf nicht mehr.
    #[test]
    fn radio_buttons_in_skin_window_scroll_view() {
        use super::super::skinforms::key_of;
        use jam_render::window::{PointerButton as MouseButton, PointerEvent};
        let skin = theme_skin();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/Farben.jamps"), None);
        w.render((100, 60));
        w.update();
        let key = key_of(0);
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        w.extra_windows(&ENV);
        let size = (80, 50);
        w.render_extra(key, size);
        let click = |w: &mut FormWindow, (x, y): (i32, i32)| {
            w.extra_pointer(key, PointerEvent::Moved(x, y));
            w.extra_pointer(key, PointerEvent::Pressed(x, y, MouseButton::Left));
            w.extra_pointer(key, PointerEvent::Released(x, y, MouseButton::Left));
            w.render_extra(key, size);
        };
        let pos = |w: &FormWindow| match w.form.pin_value("ThemeController", "Position") {
            Some(jam_skin_engine::ExprValue::Int(v)) => v,
            other => panic!("{other:?}"),
        };
        let opt = |w: &FormWindow| w.pane_form(key).unwrap().clone();
        let first = centre(&opt(&w), "LayoutContainer17Radio");
        let view = opt(&w).find("OptScroll").unwrap().rect;
        assert!(view.contains(first.0, first.1), "{first:?} in {view:?}");
        assert_eq!(pos(&w), 0);
        click(&mut w, first);
        assert_eq!(pos(&w), 2, "Klick auf „Dark“ im ScrollView");
        assert_eq!(pixel(&mut w), DARK, "Farbschema gewechselt");
        // zweiter Knopf liegt unterhalb der Ansicht: rollen, dann an der neuen Stelle klicken
        let before = centre(&opt(&w), "LayoutContainer33Radio");
        assert!(
            !view.contains(before.0, before.1),
            "erst nach dem Rollen sichtbar"
        );
        let f = w.forms.custom[k].form.clone();
        let vi = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("OptScroll"))
            .unwrap();
        assert!(w.forms.custom[k].form.set_scroll_view_offset(vi, 60));
        w.forms.custom[k].generation += 1;
        w.render_extra(key, size);
        let after = centre(&opt(&w), "LayoutContainer33Radio");
        assert_eq!(after.1, before.1 - 60, "Knopf mitgerollt");
        assert!(view.contains(after.0, after.1));
        click(&mut w, after);
        assert_eq!(pos(&w), 1, "Klick an der gerollten Stelle");
        // die alte Lage des ersten Knopfs trifft ihn nicht mehr (weggerollt)
        click(&mut w, first);
        assert_eq!(pos(&w), 1, "weggerollter Knopf nicht getroffen");
    }

    /// BUG-129 (`skin-kompatibilitaet.md` K7): `FindObject` aus dem Skript eines Schema-
    /// Providers (im Hauptfenster ausgeführt) findet auch Elemente eines anderen Fensters
    /// (`OptBg` in `opt`) und setzt sie; das eigene Formular zuerst (`Bg`). Keine Laufzeitfehler.
    #[test]
    fn find_object_reaches_other_forms() {
        use jam_skin_engine::script::Value;
        let skin = theme_skin();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/Farben.jamps"), None);
        w.render((100, 60));
        let k = w.skin_window_index("opt").unwrap();
        assert!(w.forms.custom[k].form.find("OptBg").unwrap().visible);
        w.form
            .run_event_handler("AppearanceSwitcher", Value::Nil, Value::Nil)
            .unwrap();
        assert!(
            w.form.take_script_errors().is_empty(),
            "kein „Zugriff auf nil“"
        );
        assert!(!w.form.find("Bg").unwrap().visible, "eigenes Formular");
        w.update();
        w.forms.custom[k].form.layout((80, 50));
        assert!(
            !w.forms.custom[k].form.find("OptBg").unwrap().visible,
            "Element im anderen Fenster gesetzt"
        );
    }

    /// BUG-129 Rest (`skin-kompatibilitaet.md` K11): `FindObject` findet auch Layout-Elemente
    /// (`LayoutContainer`) anderer Formulare – eines anderen Fensters (`OptBox`) und eines
    /// nicht geladenen Formulars (`LooseBox`) – und `Set('Color.ID', …)` färbt sie um; keine
    /// Laufzeitfehler.
    #[test]
    fn find_object_sets_color_of_layout_elements_elsewhere() {
        use jam_skin_engine::script::Value;
        let skin = theme_skin();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/Farben.jamps"), None);
        w.render((100, 60));
        let k = w.skin_window_index("opt").unwrap();
        let idx = |f: &jam_skin_engine::Form| {
            f.nodes()
                .iter()
                .position(|n| n.name.as_deref() == Some("OptBox"))
                .unwrap()
        };
        let opt = &w.forms.custom[k].form;
        assert_eq!(opt.color_of(idx(opt)), Some(LIGHT));
        w.form
            .run_event_handler("ToolbarColorer", Value::Nil, Value::Nil)
            .unwrap();
        assert!(
            w.form.take_script_errors().is_empty(),
            "kein „Zugriff auf nil“"
        );
        w.update();
        let opt = &w.forms.custom[k].form;
        assert_eq!(
            opt.color_of(idx(opt)),
            Some(MARK),
            "Color.ID im anderen Fenster"
        );
    }
}
