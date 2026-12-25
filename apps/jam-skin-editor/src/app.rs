//! Fenster des Editors: links Strukturbaum bzw. Ressourcen mit Filter, in der Mitte die
//! Vorschau (Ruhebild des gewählten Formulars mit Rahmen um das gewählte Element bzw. das Bild
//! der gewählten Ressource), rechts Inspektor bzw. Ressourcen-Details mit Rückverweisen; seit
//! Z2 mit Editor unter dem Inspektor, Menüs „Datei“/„Bearbeiten“, Dialogen und Speichern.
//!
//! Bedienung (Liste): Tippen filtert (Name oder Klasse), Rücktaste löscht, Escape leert den
//! Filter; ↑/↓, Bild ↑/↓, Pos1/Ende wählen; ←/→ klappen zu/auf, Eingabe klappt um; F4
//! wechselt Struktur/Ressourcen; Tab wechselt zum Inspektor. Einfg legt an, Entf löscht,
//! F2 benennt um, Strg+D dupliziert, Alt+↑/↓ verschiebt, Alt+←/→ rückt aus/ein; Ziehen im Baum
//! verschiebt. Inspektor: ↑/↓ wählt, Eingabe/F2 öffnet den Editor, Entf setzt auf die Vorgabe
//! zurück, Tab/Escape zurück zur Liste. Editor: Tippen, Tab nächstes Feld, ↑/↓ wählt, Eingabe
//! übernimmt, Escape bricht ab. Überall: Strg+Z/Strg+Y (Strg+Umschalt+Z), Strg+S speichert,
//! Strg+Umschalt+S speichert unter, Strg+O öffnet, Strg+Q beendet.
//!
//! Z3 (Ressourcen): Menü „Ressourcen“ mit Importieren (Strg+I, auch per Ablegen, mehrere
//! Dateien), Exportieren (Strg+E; alle: Strg+Umschalt+E), Ersetzen, Umbenennen mit
//! Verweis-Korrektur (F2), Löschen mit Warnung (Entf), „Ungenutzte finden“; Filter
//! „Ungenutzt“; Rückverweise und verwendete Ressourcen springen in den Baum bzw. die Liste.
//!
//! Z4 (Textur-Editor): Enter bzw. Strg+T auf einem Bild öffnet den Textur-Editor in der
//! Vorschau (Zoom Strg+Plus/Minus, Einzelbild Alt+Links/Rechts, Animation Strg+P, Escape schließt);
//! seine Einstellungen stehen als Zeilen im Inspektor.
//!
//! Z5 (Skripte, Bindungen): Enter bzw. Strg+T auf einem Skript öffnet den Skript-Editor über
//! Vorschau und Inspektor (Fokus „Code“); Strg+H legt für das gewählte Ereignis einen Handler
//! bzw. für ein Formular das Formularskript an. Bindungen sind Zeilen des Inspektors.

mod clipops;
mod draw;
mod modal;
mod ops;
mod panel;
mod preview;
mod resops;
mod script;
mod texedit;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_render::dock::{self, EdgeHit, Insets};
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent, Reaction, WindowContent};
use jam_render::{Rect, Surface};
use jam_skin_engine::menu::MenuLook;

use crate::edit::{ElPath, History, Place};
use crate::editors::FieldEditor;
use crate::i18n::{tr, trf};
use crate::inspect::{self, Default as Dflt, Row, Section};
use crate::model::SkinModel;
use crate::ui::{self, Palette};

/// Anfangsgröße des Fensters.
pub const SIZE: (u32, u32) = (1100, 720);
/// Mindestgröße.
pub const MIN_SIZE: (u32, u32) = (760, 520);
/// Kopfzeile (Titel, Schließen)
pub const HEAD_H: i32 = 30;
/// Werkzeugleiste
pub const TOOL_H: i32 = 32;
/// Statuszeile
pub const STATUS_H: i32 = 22;
/// Breite der linken Spalte
pub const LEFT_W: i32 = 300;
/// Breite der rechten Spalte (Vorgabe; mit der Trennlinie verstellbar, BUG-081)
pub const RIGHT_W: i32 = 420;
/// Kleinste Breite der rechten Spalte
pub const RIGHT_MIN: i32 = 280;
/// Kleinste Breite der Vorschau beim Verbreitern der rechten Spalte
pub const PREVIEW_MIN: i32 = 160;
/// Breite der Bildlaufleiste der linken Liste (BUG-081)
pub const BAR_W: i32 = 10;
/// Zeilenhöhe der Listen
pub const ROW_H: i32 = 18;
/// Einrückung je Ebene im Baum
pub const INDENT: i32 = 14;
/// Höhe des Editors unter dem Inspektor
pub const PANEL_H: i32 = 220;
/// Höhe eines Menüeintrags
pub const MENU_ROW: i32 = 22;

/// Linke Spalte: Struktur oder Ressourcen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Tree,
    Resources,
}

/// Tastaturfokus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Inspector,
    Edit,
    /// Skript-Editor (Z5)
    Code,
    /// Vorschau (Z6): Pfeiltasten verschieben die Auswahl
    Preview,
}

/// Menüs der Werkzeugleiste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    File,
    Edit,
    Res,
    /// Anordnen (Z6)
    Arrange,
}

/// Befehle der Menüs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Open,
    Save,
    SaveAs,
    /// J1: Als ACS5 exportieren (ohne `.jamps`-Erweiterungen)
    ExportAcs5,
    Quit,
    Undo,
    Redo,
    NewElement,
    Duplicate,
    Rename,
    Delete,
    MoveUp,
    MoveDown,
    Outdent,
    Indent,
    NewForm,
    DeleteForm,
    Import,
    Export,
    ExportOriginal,
    ExportAll,
    Replace,
    ResRename,
    ResDelete,
    FindUnused,
    ToggleUnused,
    EditTexture,
    EditScript,
    NewHandler,
    // Z6
    NewSkin,
    Copy,
    Cut,
    Paste,
    CloneForm,
    ToggleGrid,
    Align(crate::arrange::Align),
}

/// Was nach „Speichern/Verwerfen“ geschieht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum After {
    Close,
    /// Dateiauswahl zum Öffnen
    OpenDialog,
    /// diese Datei öffnen
    Open(PathBuf),
    /// neuen Skin aus der Vorlage anlegen (Z6)
    NewSkin,
}

/// Wofür eine Frage dient (Z5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AskFor {
    /// Speichern trotz Skriptfehlern (zuletzt gültiger Baum) / zur Fehlerstelle (Skript)
    SaveWithErrors(Option<After>, String),
    /// Elementnamen auch in Skripten ändern
    ScriptRename(Box<crate::edit::Step>),
}

/// Wofür eine Texteingabe dient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptFor {
    /// Baumeintrag umbenennen
    Rename(usize),
    NewForm,
    /// gewähltes Formular klonen (Z6)
    CloneForm(usize),
    /// Ressource (Index in `Skin::resources`) umbenennen
    ResRename(usize),
}

/// Eintrag in „Ungenutzte finden“.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnusedItem {
    /// Index in `Skin::resources`
    pub index: usize,
    pub label: String,
    /// möglicherweise genutzt (nicht wählbar), mit Grund
    pub reason: Option<String>,
    pub checked: bool,
}

/// Sprungziel aus dem Inspektor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Jump {
    /// Element (Formular, Name) im Baum
    Element(String, String),
    /// Ressource (Index in `Skin::resources`)
    Resource(usize),
}

/// Dialoge über dem Fenster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modal {
    /// Texteingabe mit Begründung bei Ablehnung
    Prompt {
        purpose: PromptFor,
        text: String,
        error: Option<String>,
    },
    /// Klasse für ein neues Element wählen
    NewElement { sel: usize, scroll: usize },
    /// Ungespeicherte Änderungen: Speichern / Verwerfen / Abbrechen
    Confirm { then: After, sel: usize },
    /// Import: Name schon vergeben – Ersetzen / Umbenennen / Abbrechen
    Conflict {
        item: crate::res::Imported,
        existing: usize,
        sel: usize,
    },
    /// Liste zur Kenntnis (geänderte Stellen, abgelehnte Dateien)
    Report {
        title: String,
        lines: Vec<String>,
        scroll: usize,
    },
    /// Löschen einer benutzten Ressource: Löschen / Abbrechen
    ConfirmDelete {
        index: usize,
        lines: Vec<String>,
        sel: usize,
    },
    /// Frage mit Liste: erster Knopf führt aus, zweiter die Alternative (Z5)
    Ask {
        purpose: AskFor,
        title: String,
        lines: Vec<String>,
        sel: usize,
    },
    /// Ungenutzte Ressourcen zum Löschen wählen
    Unused {
        items: Vec<UnusedItem>,
        sel: usize,
        scroll: usize,
    },
}

/// Ziehen im Baum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeDrag {
    pub from: usize,
    pub start: (i32, i32),
    pub active: bool,
    pub target: Option<(usize, Place)>,
}

/// Laufende Dateiauswahl.
enum Chooser {
    Open(Receiver<Choice>),
    SaveAs(Receiver<Choice>, Option<After>),
    /// J1: Export als ACS5
    ExportAcs5(Receiver<Choice>),
    /// Dateien importieren
    Import(Receiver<Choice>),
    /// Inhalt der Ressource (Index in `Skin::resources`) ersetzen
    Replace(Receiver<Choice>, usize),
    /// eine Ressource exportieren (Index, als PNG)
    Export(Receiver<Choice>, usize, bool),
    /// alle in einen Ordner (als PNG)
    ExportAll(Receiver<Choice>, bool),
    /// DPI-Variante (Bild, dpi) importieren
    Variant(Receiver<Choice>, usize, u32),
}

impl Chooser {
    fn rx(&self) -> &Receiver<Choice> {
        match self {
            Chooser::Open(r)
            | Chooser::SaveAs(r, _)
            | Chooser::ExportAcs5(r)
            | Chooser::Import(r)
            | Chooser::Replace(r, _)
            | Chooser::Export(r, _, _)
            | Chooser::ExportAll(r, _)
            | Chooser::Variant(r, _, _) => r,
        }
    }
}

/// `v · num / den`, gerundet (BUG-110).
fn scale_div(v: i32, num: i64, den: i64) -> i32 {
    if num == den || den == 0 {
        return v;
    }
    let p = i64::from(v) * num;
    let q = if p >= 0 {
        (p + den / 2) / den
    } else {
        (p - den / 2) / den
    };
    q.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// BUG-105: Endungen der Skins, die der Editor öffnet (`.jamps` zuerst).
pub const SKIN_EXTENSIONS: [&str; 5] = ["jamps", "acs5", "acs4", "acs3", "acs"];

/// Ist `p` eine Skin-Datei (Endung aus [`SKIN_EXTENSIONS`], Groß-/Kleinschreibung egal)?
pub fn is_skin_file(p: &std::path::Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SKIN_EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Filter der Dateiauswahl „Skin öffnen“: Skins, dann alle Dateien.
pub fn open_filters() -> Vec<chooser::FileFilter> {
    vec![
        chooser::FileFilter::extensions(tr("chooser.filter.skins"), &SKIN_EXTENSIONS),
        chooser::FileFilter::all(tr("chooser.filter.all")),
    ]
}

/// Flächen des Fensters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Areas {
    pub close: Rect,
    pub menu_file: Rect,
    pub menu_edit: Rect,
    pub menu_res: Rect,
    pub menu_arrange: Rect,
    /// D5: Auswahl „Skalierung“ der Vorschau
    pub scale: Rect,
    pub tab_tree: Rect,
    pub tab_res: Rect,
    pub filter: Rect,
    pub list: Rect,
    pub preview: Rect,
    pub right: Rect,
    /// Trennlinie zwischen Vorschau und rechter Spalte (zum Ziehen, BUG-081)
    pub splitter: Rect,
    pub status: Rect,
}

impl Areas {
    /// Flächen für die Fenstergröße (rechte Spalte in Vorgabebreite).
    #[cfg(test)]
    pub fn of(size: (u32, u32)) -> Areas {
        Areas::with(size, RIGHT_W)
    }

    /// Flächen für die Fenstergröße und die gewünschte Breite der rechten Spalte (begrenzt
    /// auf [`RIGHT_MIN`] und so, dass die Vorschau [`PREVIEW_MIN`] behält).
    pub fn with(size: (u32, u32), right_w: i32) -> Areas {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let right_w = right_w.min(w - LEFT_W - PREVIEW_MIN - 12).max(RIGHT_MIN);
        let top = HEAD_H + TOOL_H;
        let body_h = (h - top - STATUS_H).max(0);
        let left = Rect::new(0, top, LEFT_W, body_h);
        let tabw = (LEFT_W - 16) / 2;
        Areas {
            close: Rect::new(w - HEAD_H, 0, HEAD_H, HEAD_H),
            menu_file: Rect::new(8, HEAD_H + 5, 80, 22),
            menu_edit: Rect::new(92, HEAD_H + 5, 100, 22),
            menu_res: Rect::new(196, HEAD_H + 5, 100, 22),
            menu_arrange: Rect::new(300, HEAD_H + 5, 100, 22),
            scale: Rect::new(w - 168, HEAD_H + 5, 160, 22),
            tab_tree: Rect::new(6, top + 4, tabw, 22),
            tab_res: Rect::new(10 + tabw, top + 4, tabw, 22),
            filter: Rect::new(6, top + 30, LEFT_W - 12, 22),
            list: Rect::new(6, top + 58, LEFT_W - 12, (left.h - 62).max(0)),
            preview: Rect::new(
                LEFT_W + 6,
                top + 6,
                (w - LEFT_W - right_w - 12).max(0),
                (body_h - 12).max(0),
            ),
            right: Rect::new(w - right_w, top, right_w, body_h),
            splitter: Rect::new(w - right_w - 4, top, 7, body_h),
            status: Rect::new(0, h - STATUS_H, w, STATUS_H),
        }
    }

    /// Filterfeld der Ressourcen (Platz für den Schalter „Ungenutzt“) und der Schalter.
    pub fn res_filter(&self) -> (Rect, Rect) {
        let f = self.filter;
        (
            Rect::new(f.x, f.y, f.w - 96, f.h),
            Rect::new(f.right() - 90, f.y, 90, f.h),
        )
    }

    /// Fläche des Editors (unten in der rechten Spalte).
    pub fn panel(&self) -> Rect {
        Rect::new(
            self.right.x,
            self.right.bottom() - PANEL_H,
            self.right.w,
            PANEL_H,
        )
    }
}

/// Spalten des Inspektors (x-Anfang, Breite).
fn insp_cols(right: Rect) -> [(i32, i32); 4] {
    let x0 = right.x + 8;
    let w = right.w - 16;
    let a = w * 31 / 100;
    let b = w * 18 / 100;
    let c = w * 28 / 100;
    [
        (x0, a),
        (x0 + a, b),
        (x0 + a + b, c),
        (x0 + a + b + c, w - a - b - c),
    ]
}

/// Inhalt des Inspektors als Zeilen zum Zeichnen.
#[derive(Debug, Clone, PartialEq)]
pub enum InspLine {
    /// Überschrift (Klasse/Gruppe bzw. Element)
    Title(String),
    /// Eigenschaft
    Prop(Row),
    /// Freier Text (Formularangaben, Ressourcen)
    Text(String, String),
    /// Verweis mit Sprungziel (Bezeichnung, Text, Ziel)
    Link(String, String, Jump),
}

impl InspLine {
    /// Schlüssel wählbarer Zeilen (Eigenschaft: Name, Verweis: `@` + Text).
    pub fn key(&self) -> Option<String> {
        match self {
            InspLine::Prop(r) => Some(r.name.clone()),
            InspLine::Link(_, v, _) => Some(format!("@{v}")),
            _ => None,
        }
    }
}

/// Der Editor.
pub struct Editor {
    pub model: Option<SkinModel>,
    /// Fehlermeldung (rot)
    pub message: Option<String>,
    /// Hinweis (z. B. gespeichert)
    pub info: Option<String>,
    pub tab: Tab,
    pub focus: Focus,
    pub tree_filter: String,
    pub res_filter: String,
    /// aufgeklappte Baumeinträge (Formularname, Pfad)
    pub expanded: HashSet<(String, Option<ElPath>)>,
    /// gewählter Baumeintrag
    pub selected: Option<usize>,
    pub tree_scroll: usize,
    /// gewählte Ressource (Index in `SkinModel::resources`)
    pub res_selected: Option<usize>,
    pub res_scroll: usize,
    /// Filter: nur ungenutzte Ressourcen
    pub res_unused_only: bool,
    /// laufender Import (Konflikte werden nacheinander gefragt)
    import: Option<resops::ImportJob>,
    /// Textur-Editor (Z4), offen in der Ressourcenansicht
    pub tex: Option<texedit::TexView>,
    /// Skript-Editor (Z5), offen in der Ressourcenansicht
    pub script: Option<script::ScriptView>,
    /// Speichern ohne erneute Frage nach Skriptfehlern (nach Bestätigung)
    save_with_errors: bool,
    pub insp_scroll: usize,
    /// gewählte Zeile des Inspektors (Name)
    pub insp_sel: Option<String>,
    /// Bildlauf der Vorschau (x, y)
    pub preview_scroll: (i32, i32),
    /// offener Editor
    pub editor: Option<FieldEditor>,
    pub history: History,
    pub menu: Option<Menu>,
    pub modal: Option<Modal>,
    pub drag: Option<TreeDrag>,
    /// weitere gewählte Elemente des aktuellen Formulars (Z6, Mehrfachauswahl)
    pub multi: Vec<ElPath>,
    /// Ziehen in der Vorschau (Z6)
    pub pdrag: Option<preview::PreviewDrag>,
    /// Element unter der Maus (F6b, BUG-043): nur bei Wechsel neu zeichnen
    pub hover: Option<Hover>,
    /// Raster beim Verschieben (Z6)
    pub grid: bool,
    /// D5 (`ui-scaling.md` §6): Skalierung der Vorschau in Prozent; `None` = Faktor des
    /// Editorfensters
    pub preview_scale: Option<u16>,
    /// BUG-110: Faktor des Editorfensters in Prozent für die Umrechnung der Vorschau
    /// (`None` = der der Fensterschicht; gesetzt in Tests, die nicht den gemeinsamen Faktor
    /// verstellen dürfen)
    pub ui_pct: Option<u16>,
    /// Zwischenablage (Z6; in Tests nur lokal)
    pub clip: jam_desktop::clipboard::Clipboard,
    /// BUG-081: Breite der rechten Spalte (gewünscht; begrenzt in [`Areas::with`])
    pub right_w: i32,
    /// BUG-081: Ziehen der Trennlinie (Maus-x und Breite beim Drücken)
    split_drag: Option<(i32, i32)>,
    /// BUG-081: Ziehen des Schiebers der linken Liste (Abstand Maus – Schieberanfang)
    bar_drag: Option<i32>,
    look: MenuLook,
    palette: Palette,
    mods: KeyModifiers,
    chooser: Option<Chooser>,
    size: (u32, u32),
    /// Testzugang: Zustand nach jedem Zeichnen in diese Datei
    state_file: Option<PathBuf>,
}

/// Rückmeldung unter der Maus (F6b, BUG-043).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hover {
    /// Zeile einer Liste (Baum, Ressourcen, Inspektor, Menü)
    Row(Rect),
    /// Knopf bzw. Menü- oder Kartenkopf
    Button(Rect),
    /// Element der Vorschau (Fensterkoordinaten)
    Element(Rect),
}

impl Editor {
    /// Leerer Editor.
    pub fn new() -> Editor {
        let (look, palette) = ui::look();
        Editor {
            model: None,
            message: None,
            info: None,
            tab: Tab::Tree,
            focus: Focus::List,
            tree_filter: String::new(),
            res_filter: String::new(),
            expanded: HashSet::new(),
            selected: None,
            tree_scroll: 0,
            res_selected: None,
            res_scroll: 0,
            res_unused_only: false,
            import: None,
            tex: None,
            script: None,
            save_with_errors: false,
            insp_scroll: 0,
            insp_sel: None,
            preview_scroll: (0, 0),
            editor: None,
            history: History::default(),
            menu: None,
            modal: None,
            drag: None,
            multi: Vec::new(),
            clip: {
                let mut c = jam_desktop::clipboard::Clipboard::default();
                c.local_only = cfg!(test);
                c
            },
            pdrag: None,
            hover: None,
            right_w: RIGHT_W,
            split_drag: None,
            bar_drag: None,
            grid: true,
            preview_scale: None,
            ui_pct: None,
            look,
            palette,
            mods: KeyModifiers::default(),
            chooser: None,
            size: SIZE,
            state_file: std::env::var_os("JAM_SKIN_EDITOR_STATE").map(PathBuf::from),
        }
    }

    /// Skin öffnen; Fehler als Meldung.
    pub fn open(&mut self, path: &Path) {
        match SkinModel::open(path) {
            Ok(m) => self.set_model(m),
            Err(e) => self.message = Some(e),
        }
    }

    /// Geöffneten Skin übernehmen: erstes Formular gewählt und aufgeklappt.
    pub fn set_model(&mut self, m: SkinModel) {
        self.expanded.clear();
        if let Some(f) = m.forms.first() {
            self.expanded.insert((f.name.clone(), None));
        }
        self.selected = (!m.tree.is_empty()).then_some(0);
        self.res_selected = (!m.resources.is_empty()).then_some(0);
        self.message = None;
        self.info = None;
        self.tree_filter.clear();
        self.res_filter.clear();
        self.res_unused_only = false;
        self.import = None;
        self.tex = None;
        self.script = None;
        self.tree_scroll = 0;
        self.res_scroll = 0;
        self.insp_scroll = 0;
        self.insp_sel = None;
        self.preview_scroll = (0, 0);
        self.editor = None;
        self.modal = None;
        self.focus = Focus::List;
        self.history = History::default();
        self.multi.clear();
        self.pdrag = None;
        self.model = Some(m);
    }

    /// Ungespeicherte Änderungen?
    pub fn dirty(&self) -> bool {
        self.model
            .as_ref()
            .is_some_and(|m| m.untitled || self.history.dirty())
    }

    // ---------- Listen ----------

    fn tree_key(&self, k: usize) -> Option<(String, Option<ElPath>)> {
        let m = self.model.as_ref()?;
        let e = m.tree.get(k)?;
        Some((m.forms[e.form].name.clone(), e.path.clone()))
    }

    fn is_expanded(&self, k: usize) -> bool {
        self.tree_key(k)
            .is_some_and(|key| self.expanded.contains(&key))
    }

    fn set_expanded(&mut self, k: usize, on: bool) {
        if let Some(key) = self.tree_key(k) {
            if on {
                self.expanded.insert(key);
            } else {
                self.expanded.remove(&key);
            }
        }
    }

    /// Sichtbare Baumeinträge: ohne Filter unter aufgeklappten Eltern; mit Filter die
    /// Treffer und ihre Vorfahren.
    pub fn visible_tree(&self) -> Vec<usize> {
        let Some(m) = &self.model else {
            return Vec::new();
        };
        let f = self.tree_filter.trim();
        if f.is_empty() {
            let mut out = Vec::new();
            for (k, e) in m.tree.iter().enumerate() {
                let mut p = e.parent;
                let mut shown = true;
                while let Some(q) = p {
                    if !self.is_expanded(q) {
                        shown = false;
                        break;
                    }
                    p = m.tree[q].parent;
                }
                if shown {
                    out.push(k);
                }
            }
            return out;
        }
        let mut keep = vec![false; m.tree.len()];
        for (k, e) in m.tree.iter().enumerate() {
            if e.matches(f) {
                let mut p = Some(k);
                while let Some(q) = p {
                    keep[q] = true;
                    p = m.tree[q].parent;
                }
            }
        }
        (0..m.tree.len()).filter(|&k| keep[k]).collect()
    }

    /// Sichtbare Ressourcen (Filter auf Name und Art).
    pub fn visible_resources(&self) -> Vec<usize> {
        let Some(m) = &self.model else {
            return Vec::new();
        };
        let f = self.res_filter.trim().to_lowercase();
        (0..m.resources.len())
            .filter(|&k| {
                let r = &m.resources[k];
                (!self.res_unused_only || r.uses.is_empty() && r.possibly.is_none())
                    && (f.is_empty()
                        || r.name.to_lowercase().contains(&f)
                        || kind_label(r.kind).to_lowercase().contains(&f))
            })
            .collect()
    }

    fn list_rows(&self) -> usize {
        (self.areas().list.h / ROW_H).max(1) as usize
    }

    /// Flächen mit der eingestellten Breite der rechten Spalte (BUG-081).
    pub fn areas(&self) -> Areas {
        Areas::with(self.size, self.right_w)
    }

    /// Einträge der linken Liste (Baum bzw. Ressourcen, gefiltert).
    fn list_len(&self) -> usize {
        match self.tab {
            Tab::Tree => self.visible_tree().len(),
            Tab::Resources => self.visible_resources().len(),
        }
    }

    /// Bildlauf der linken Liste.
    fn list_scroll(&self) -> usize {
        match self.tab {
            Tab::Tree => self.tree_scroll,
            Tab::Resources => self.res_scroll,
        }
    }

    /// Setzt den Bildlauf der linken Liste (begrenzt).
    fn set_list_scroll(&mut self, v: isize) {
        let max = self.list_len().saturating_sub(self.list_rows());
        let v = v.clamp(0, max as isize) as usize;
        match self.tab {
            Tab::Tree => self.tree_scroll = v,
            Tab::Resources => self.res_scroll = v,
        }
    }

    /// BUG-081: Bildlaufleiste der linken Liste (Leiste, Schieber), nur wenn nicht alle
    /// Einträge passen.
    pub fn list_bar(&self) -> Option<(Rect, Rect)> {
        let a = self.areas();
        let (len, rows) = (self.list_len(), self.list_rows());
        if len <= rows {
            return None;
        }
        let track = Rect::new(
            a.list.right() - 1 - BAR_W,
            a.list.y + 1,
            BAR_W,
            a.list.h - 2,
        );
        let th = ((track.h as usize * rows / len) as i32).clamp(16.min(track.h), track.h);
        let max = len - rows;
        let ty =
            track.y + ((track.h - th) as usize * self.list_scroll().min(max) / max.max(1)) as i32;
        Some((track, Rect::new(track.x, ty, BAR_W, th)))
    }

    /// Breite der Zeilen der linken Liste (ohne Bildlaufleiste).
    pub fn list_row_w(&self) -> i32 {
        let a = self.areas();
        a.list.w
            - 2
            - if self.list_bar().is_some() {
                BAR_W + 1
            } else {
                0
            }
    }

    fn filter_mut(&mut self) -> &mut String {
        match self.tab {
            Tab::Tree => &mut self.tree_filter,
            Tab::Resources => &mut self.res_filter,
        }
    }

    /// Filter geändert: Auswahl auf den ersten Treffer, wenn die bisherige nicht mehr passt.
    fn filter_changed(&mut self) {
        match self.tab {
            Tab::Tree => {
                let v = self.visible_tree();
                let f = self.tree_filter.trim().to_owned();
                let m = self.model.as_ref();
                let first_hit = v
                    .iter()
                    .copied()
                    .find(|&k| f.is_empty() || m.is_some_and(|m| m.tree[k].matches(&f)));
                if self.selected.is_none_or(|s| !v.contains(&s))
                    || (!f.is_empty()
                        && self
                            .selected
                            .is_some_and(|s| m.is_some_and(|m| !m.tree[s].matches(&f))))
                {
                    self.select_entry(first_hit);
                }
                self.tree_scroll = 0;
                self.reveal_selected();
            }
            Tab::Resources => {
                let v = self.visible_resources();
                if self.res_selected.is_none_or(|s| !v.contains(&s)) {
                    self.res_selected = v.first().copied();
                }
                self.res_scroll = 0;
            }
        }
    }

    fn select_entry(&mut self, k: Option<usize>) {
        if self.selected != k {
            self.multi.clear();
            self.close_editor(true);
            self.insp_scroll = 0;
            self.insp_sel = None;
            let form_changed = match (&self.model, self.selected, k) {
                (Some(m), Some(a), Some(b)) => {
                    m.tree.get(a).map(|e| e.form) != m.tree.get(b).map(|e| e.form)
                }
                _ => true,
            };
            if form_changed {
                self.preview_scroll = (0, 0);
            }
        }
        self.selected = k;
    }

    /// Gewählten Eintrag in den sichtbaren Bereich rollen.
    fn reveal_selected(&mut self) {
        let rows = self.list_rows();
        match self.tab {
            Tab::Tree => {
                let v = self.visible_tree();
                if let Some(i) = self.selected.and_then(|s| v.iter().position(|&x| x == s)) {
                    if i < self.tree_scroll {
                        self.tree_scroll = i;
                    } else if i >= self.tree_scroll + rows {
                        self.tree_scroll = i + 1 - rows;
                    }
                }
            }
            Tab::Resources => {
                let v = self.visible_resources();
                if let Some(i) = self
                    .res_selected
                    .and_then(|s| v.iter().position(|&x| x == s))
                {
                    if i < self.res_scroll {
                        self.res_scroll = i;
                    } else if i >= self.res_scroll + rows {
                        self.res_scroll = i + 1 - rows;
                    }
                }
            }
        }
    }

    /// Vorfahren von `k` aufklappen.
    fn expand_to(&mut self, k: usize) {
        let mut p = self.model.as_ref().and_then(|m| m.tree.get(k)?.parent);
        while let Some(q) = p {
            self.set_expanded(q, true);
            p = self.model.as_ref().and_then(|m| m.tree[q].parent);
        }
    }

    /// Element `node` im Formular `form` wählen (aus der Vorschau): Vorfahren aufklappen, bei
    /// verdeckendem Filter den Filter leeren.
    pub fn select_node(&mut self, form: usize, node: Option<usize>) -> bool {
        let Some(k) = self.model.as_ref().and_then(|m| m.entry_of(form, node)) else {
            return false;
        };
        self.reveal_entry(k);
        true
    }

    /// Eintrag wählen und sichtbar machen.
    fn reveal_entry(&mut self, k: usize) {
        self.expand_to(k);
        self.tab = Tab::Tree;
        self.select_entry(Some(k));
        if !self.visible_tree().contains(&k) {
            self.tree_filter.clear();
        }
        self.reveal_selected();
    }

    /// Gewähltes Formular (der gewählte Eintrag gehört dazu).
    pub fn current_form(&self) -> Option<usize> {
        let m = self.model.as_ref()?;
        Some(
            self.selected
                .and_then(|s| m.tree.get(s))
                .map_or(0, |e| e.form),
        )
        .filter(|&f| f < m.forms.len())
    }

    fn move_selection(&mut self, delta: isize, absolute: Option<bool>) {
        let (v, cur) = match self.tab {
            Tab::Tree => (self.visible_tree(), self.selected),
            Tab::Resources => (self.visible_resources(), self.res_selected),
        };
        if v.is_empty() {
            return;
        }
        let i = cur.and_then(|c| v.iter().position(|&x| x == c));
        let n = v.len() as isize;
        let j = match absolute {
            Some(true) => 0,
            Some(false) => n - 1,
            None => match i {
                Some(i) => (i as isize + delta).clamp(0, n - 1),
                None => 0,
            },
        } as usize;
        match self.tab {
            Tab::Tree => self.select_entry(Some(v[j])),
            Tab::Resources => self.res_selected = Some(v[j]),
        }
        self.reveal_selected();
    }

    fn toggle(&mut self, k: usize) {
        let on = !self.is_expanded(k);
        self.set_expanded(k, on);
    }

    fn left_right(&mut self, right: bool) {
        let Some(k) = self.selected else { return };
        let Some(m) = &self.model else { return };
        let Some(e) = m.tree.get(k) else { return };
        let (has, parent) = (e.has_children, e.parent);
        let filtering = !self.tree_filter.trim().is_empty();
        let expanded = self.is_expanded(k);
        if right {
            if has && !expanded && !filtering {
                self.set_expanded(k, true);
            } else if has {
                let first = self.visible_tree().into_iter().find(|&x| {
                    self.model
                        .as_ref()
                        .is_some_and(|m| m.tree[x].parent == Some(k))
                });
                if first.is_some() {
                    self.select_entry(first);
                }
            }
        } else if has && expanded && !filtering {
            self.set_expanded(k, false);
        } else if let Some(p) = parent {
            self.select_entry(Some(p));
        }
        self.reveal_selected();
    }

    // ---------- Inspektor ----------

    /// Zeilen der rechten Spalte für die aktuelle Auswahl.
    pub fn inspector_lines(&self) -> Vec<InspLine> {
        let Some(m) = &self.model else {
            return Vec::new();
        };
        let mut out = Vec::new();
        match self.tab {
            Tab::Tree => {
                let Some(k) = self.selected else { return out };
                let Some(e) = m.tree.get(k) else { return out };
                let f = &m.forms[e.form];
                if e.is_form() {
                    out.push(InspLine::Title(trf("insp.form", &[("name", &f.name)])));
                    match &f.form {
                        Ok(form) => {
                            let (iw, ih) = form.initial_size();
                            let (mw, mh) = form.min_size();
                            let (xw, xh) = form.max_size();
                            let side = |v: Option<u32>| {
                                v.map_or_else(|| tr("insp.free").to_owned(), |v| v.to_string())
                            };
                            out.push(InspLine::Text(
                                tr("insp.size_initial").into(),
                                format!("{iw} × {ih}"),
                            ));
                            out.push(InspLine::Text(
                                tr("insp.size_min").into(),
                                format!("{mw} × {mh}"),
                            ));
                            out.push(InspLine::Text(
                                tr("insp.size_max").into(),
                                format!("{} × {}", side(xw), side(xh)),
                            ));
                            out.push(InspLine::Text(
                                tr("insp.elements").into(),
                                form.nodes().len().to_string(),
                            ));
                            for w in form.warnings() {
                                out.push(InspLine::Text(tr("insp.warning").into(), w.clone()));
                            }
                        }
                        Err(err) => {
                            out.push(InspLine::Text(tr("insp.error").into(), err.clone()));
                        }
                    }
                    return out;
                }
                let Some(el) = m.element(k) else { return out };
                let props = inspect::props_of(el);
                let spec = inspect::spec_class(&e.class, &props);
                let head = format!(
                    "{} — {}{}",
                    if e.name.is_empty() { "–" } else { &e.name },
                    e.class,
                    spec.map(|s| format!(" ({})", s.class)).unwrap_or_default()
                );
                out.push(InspLine::Title(head));
                if let Some(r) = self.selected_rect() {
                    out.push(InspLine::Text(
                        tr("insp.rect").into(),
                        format!("{}, {} · {} × {}", r.x, r.y, r.w, r.h),
                    ));
                }
                if spec.is_none() {
                    out.push(InspLine::Text(
                        tr("insp.spec").into(),
                        tr("insp.no_spec").into(),
                    ));
                }
                let name = (!e.name.is_empty()).then_some(e.name.as_str());
                for s in inspect::sections(&e.class, name, &props) {
                    out.push(InspLine::Title(section_title(&s)));
                    out.extend(s.rows.into_iter().map(InspLine::Prop));
                }
                // BUG-111: Ketten über das Ressourcen-Verzeichnis
                let chains = if e.name.is_empty() {
                    Vec::new()
                } else {
                    m.texture_chains(&f.name, &e.name)
                };
                let in_chain: Vec<usize> = chains
                    .iter()
                    .flat_map(|(_, c)| c.iter().filter_map(|s| s.target()))
                    .collect();
                // verwendete Ressourcen (Sprung in die Ressourcenliste)
                let used: Vec<&crate::model::ResEntry> = m
                    .resources
                    .iter()
                    .filter(|r| {
                        !e.name.is_empty()
                            && r.uses.iter().any(|u| {
                                u.form.as_deref() == Some(f.name.as_str())
                                    && u.element.as_deref() == Some(e.name.as_str())
                            })
                    })
                    .collect();
                let mut all = in_chain.clone();
                all.extend(used.iter().map(|r| r.index));
                all.sort_unstable();
                all.dedup();
                out.push(InspLine::Title(trf(
                    "insp.uses_res",
                    &[("n", &all.len().to_string())],
                )));
                for (prop, chain) in &chains {
                    // Verzeichniseintrag springt zur Bildressource der Kette
                    let image = chain.iter().find_map(|s| match s {
                        crate::model::ChainStep::Image { index, .. } => *index,
                        _ => None,
                    });
                    for (k, step) in chain.iter().enumerate() {
                        let label = if k == 0 { prop.clone() } else { String::new() };
                        let (text, target) = chain_line(step, image);
                        out.push(match target {
                            Some(t) => InspLine::Link(label, text, Jump::Resource(t)),
                            None => InspLine::Text(label, text),
                        });
                    }
                }
                for r in used.into_iter().filter(|r| !in_chain.contains(&r.index)) {
                    let props: Vec<&str> = r
                        .uses
                        .iter()
                        .filter(|u| u.element.as_deref() == Some(e.name.as_str()))
                        .map(|u| u.property.as_str())
                        .collect();
                    out.push(InspLine::Link(
                        props.join(", "),
                        format!("{} ({})", r.name, kind_label(r.kind)),
                        Jump::Resource(r.index),
                    ));
                }
            }
            Tab::Resources if self.tex.is_some() => return self.tex_lines(),
            Tab::Resources => {
                let Some(r) = self.res_selected.and_then(|k| m.resources.get(k)) else {
                    return out;
                };
                out.push(InspLine::Title(r.name.clone()));
                out.push(InspLine::Text(
                    tr("res.kind").into(),
                    kind_label(r.kind).into(),
                ));
                out.push(InspLine::Text(
                    tr("res.size").into(),
                    trf("res.bytes", &[("n", &r.size.to_string())]),
                ));
                if let Some(img) = m.image_of(r) {
                    out.push(InspLine::Text(
                        tr("res.pixels").into(),
                        format!("{} × {}", img.width(), img.height()),
                    ));
                }
                if let Some(f) = &r.family {
                    out.push(InspLine::Text(tr("res.family").into(), f.clone()));
                }
                // Textur-Einstellungen (Z4), bearbeitbar im Textur-Editor
                if r.kind == jam_skin_format::ResourceKind::Image {
                    if let Ok(img) = crate::tex::image_at(&m.skin, r.index) {
                        let s = crate::tex::TexSettings::of(&img);
                        for f in crate::tex::Field::ALL {
                            out.push(InspLine::Text(f.name().into(), f.value(&s)));
                        }
                        out.push(InspLine::Text("XDPI".into(), s.xdpi.to_string()));
                        let missing = crate::tex::missing(&m.skin, r.index);
                        if !missing.is_empty() && missing.len() < 4 {
                            let l: Vec<String> = missing.iter().map(|d| d.to_string()).collect();
                            out.push(InspLine::Text(
                                tr("tex.dpi_missing_list").into(),
                                l.join(", "),
                            ));
                        }
                    }
                }
                out.push(InspLine::Title(trf(
                    "res.used_by",
                    &[("n", &r.uses.len().to_string())],
                )));
                if r.uses.is_empty() {
                    match &r.possibly {
                        Some(why) => {
                            out.push(InspLine::Text(tr("res.possibly").into(), why.clone()))
                        }
                        None => out.push(InspLine::Text(String::new(), tr("res.unused").into())),
                    }
                }
                for u in &r.uses {
                    let label = u.label(tr("res.schema"));
                    match (&u.form, &u.element) {
                        (Some(form), Some(el)) if m.forms.iter().any(|f| &f.name == form) => out
                            .push(InspLine::Link(
                                String::new(),
                                label,
                                Jump::Element(form.clone(), el.clone()),
                            )),
                        _ => out.push(InspLine::Text(String::new(), label)),
                    }
                }
            }
        }
        out
    }

    /// Gewählte Zeile des Inspektors (Index in `lines`).
    fn insp_index(&self, lines: &[InspLine]) -> Option<usize> {
        let n = self.insp_sel.as_deref()?;
        lines.iter().position(|l| l.key().as_deref() == Some(n))
    }

    /// Gewählte Zeile.
    pub fn selected_row(&self) -> Option<Row> {
        let lines = self.inspector_lines();
        let i = self.insp_index(&lines)?;
        match lines.into_iter().nth(i) {
            Some(InspLine::Prop(r)) => Some(r),
            _ => None,
        }
    }

    fn insp_move(&mut self, delta: isize) {
        let lines = self.inspector_lines();
        let props: Vec<usize> = (0..lines.len())
            .filter(|&i| lines[i].key().is_some())
            .collect();
        if props.is_empty() {
            return;
        }
        let cur = self
            .insp_index(&lines)
            .and_then(|i| props.iter().position(|&p| p == i));
        let j = match cur {
            Some(c) => (c as isize + delta).clamp(0, props.len() as isize - 1) as usize,
            None => 0,
        };
        self.insp_sel = lines[props[j]].key();
        // sichtbar halten
        let vis = self.insp_rows_visible();
        let i = props[j];
        if i < self.insp_scroll {
            self.insp_scroll = i;
        } else if i >= self.insp_scroll + vis {
            self.insp_scroll = i + 1 - vis;
        }
    }

    /// Rechteck des gewählten Elements im Ruhebild.
    pub fn selected_rect(&self) -> Option<Rect> {
        let m = self.model.as_ref()?;
        let e = m.tree.get(self.selected?)?;
        let n = e.node?;
        let form = m.forms[e.form].form.as_ref().ok()?;
        Some(form.nodes().get(n)?.rect)
    }

    fn insp_area(&self) -> Rect {
        let a = self.areas();
        let top = a.right.y + 4 + ROW_H + 4;
        let bottom = if self.editor.is_some() {
            a.panel().y - 2
        } else {
            a.right.bottom() - 4
        };
        Rect::new(a.right.x + 1, top, a.right.w - 2, (bottom - top).max(0))
    }

    fn insp_rows_visible(&self) -> usize {
        (self.insp_area().h / ROW_H).max(1) as usize
    }

    /// D5: Stufen der Skalierung der Vorschau.
    pub const PREVIEW_SCALES: [u16; 5] = [100, 125, 150, 175, 200];

    /// BUG-110: Faktor des Editorfensters in Prozent.
    pub fn window_pct(&self) -> u16 {
        self.ui_pct.unwrap_or_else(jam_render::ui_scale_pct)
    }

    /// D5: gewählte Skalierung der Vorschau (Vorgabe: Faktor des Editorfensters).
    pub fn preview_pct(&self) -> u16 {
        self.preview_scale.unwrap_or_else(|| self.window_pct())
    }

    /// D5: Vorschau skaliert (anders als das Editorfenster)? Dann zeigt sie das skalierte
    /// Ruhebild. BUG-110: Bearbeiten mit der Maus geht auch dann ([`Editor::to_skin`]).
    pub fn preview_scaled(&self) -> bool {
        self.preview_pct() != self.window_pct()
    }

    /// BUG-110: wählbare Stufen – die festen und die Stufe des Editorfensters (Start, z. B.
    /// 130 %), aufsteigend.
    pub fn preview_scales(&self) -> Vec<u16> {
        let mut v = Self::PREVIEW_SCALES.to_vec();
        v.push(self.window_pct());
        v.sort_unstable();
        v.dedup();
        v
    }

    /// D5: nächste Stufe (ringsum).
    pub fn next_preview_scale(&mut self) {
        let cur = self.preview_pct();
        let all = self.preview_scales();
        let next = all.iter().copied().find(|&p| p > cur).unwrap_or(all[0]);
        self.preview_scale = Some(next);
        self.pdrag = None;
    }

    /// BUG-110: Abstand in der Vorschau (logische Pixel des Editorfensters) → Skin-Pixel.
    /// Fenster-Skalierung s und Vorschau-Zoom z wirken je genau einmal: Gerätepixel =
    /// logisch · s, Skin = Gerät / z.
    pub fn to_skin(&self, v: i32) -> i32 {
        scale_div(
            v,
            i64::from(self.window_pct()),
            i64::from(self.preview_pct()),
        )
    }

    /// BUG-110: Skin-Pixel → logische Pixel der Vorschau (Umkehrung von [`Editor::to_skin`]).
    pub fn to_view(&self, v: i32) -> i32 {
        scale_div(
            v,
            i64::from(self.preview_pct()),
            i64::from(self.window_pct()),
        )
    }

    /// BUG-110: Rechteck in Skin-Pixeln → Rechteck in der Vorschau (mit Ursprung).
    pub fn view_rect(&self, r: Rect) -> Rect {
        let (ox, oy) = self.preview_origin();
        let (x, y) = (self.to_view(r.x), self.to_view(r.y));
        Rect::new(
            x + ox,
            y + oy,
            self.to_view(r.x + r.w) - x,
            self.to_view(r.y + r.h) - y,
        )
    }

    /// D5: skaliertes Ruhebild des aktuellen Formulars bereitstellen.
    fn update_scaled_preview(&mut self) {
        let pct = self.preview_pct();
        let scaled = self.preview_scaled();
        let fi = self.current_form();
        let Some(m) = self.model.as_mut() else {
            return;
        };
        for (k, f) in m.forms.iter_mut().enumerate() {
            if !scaled || Some(k) != fi {
                continue;
            }
            if f.scaled.as_ref().map(|s| s.0) != Some(pct) {
                f.scaled = f
                    .form
                    .as_mut()
                    .ok()
                    .and_then(|form| crate::model::rest_image_at(form, pct))
                    .map(|s| (pct, s));
            }
        }
    }

    /// Ursprung des Ruhebilds im Fenster.
    pub fn preview_origin(&self) -> (i32, i32) {
        let a = self.areas();
        (
            a.preview.x - self.preview_scroll.0,
            a.preview.y - self.preview_scroll.1,
        )
    }

    // ---------- Bedienung ----------

    fn start_open_chooser(&mut self) {
        if self.chooser.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let title = tr("chooser.title").to_owned();
        // BUG-105: Skins (auch `.jamps`) voreingestellt, daneben alle Dateien
        let filters = open_filters();
        std::thread::spawn(move || {
            let _ = tx.send(chooser::choose_filtered(
                ChooseKind::Files,
                &title,
                &filters,
            ));
        });
        self.chooser = Some(Chooser::Open(rx));
    }

    fn start_save_chooser(&mut self, then: Option<After>) {
        if self.chooser.is_some() {
            return;
        }
        let Some(m) = &self.model else { return };
        // J1: `.jamps` bleibt `.jamps`, alles andere wird `.acs5`
        let ext = if matches!(m.format, jam_skin_format::ContainerFormat::Jamps { .. }) {
            "jamps"
        } else {
            "acs5"
        };
        let suggested = m.path.with_extension(ext);
        let (tx, rx) = std::sync::mpsc::channel();
        let title = tr("chooser.save").to_owned();
        std::thread::spawn(move || {
            let _ = tx.send(chooser::choose_save(&title, &suggested));
        });
        self.chooser = Some(Chooser::SaveAs(rx, then));
    }

    /// J1: Dateiauswahl für „Als ACS5 exportieren“.
    fn start_export_acs5_chooser(&mut self) {
        if self.chooser.is_some() {
            return;
        }
        let Some(m) = &self.model else { return };
        let suggested = m.path.with_extension("acs5");
        let (tx, rx) = std::sync::mpsc::channel();
        let title = tr("chooser.export_acs5").to_owned();
        std::thread::spawn(move || {
            let _ = tx.send(chooser::choose_save(&title, &suggested));
        });
        self.chooser = Some(Chooser::ExportAcs5(rx));
    }

    /// Nach „Speichern“ bzw. „Verwerfen“.
    fn proceed(&mut self, then: After) -> Reaction {
        match then {
            After::Close => Reaction {
                close: true,
                ..Reaction::default()
            },
            After::OpenDialog => {
                self.start_open_chooser();
                redraw()
            }
            After::Open(p) => {
                self.open(&p);
                redraw()
            }
            After::NewSkin => {
                self.new_skin();
                redraw()
            }
        }
    }

    /// Bei ungespeicherten Änderungen erst fragen.
    fn guarded(&mut self, then: After) -> Reaction {
        if self.dirty() {
            self.close_editor(true);
            self.modal = Some(Modal::Confirm { then, sel: 0 });
            return redraw();
        }
        self.proceed(then)
    }

    /// Mausereignis (Fenstergröße aus dem letzten Zeichnen).
    pub fn pointer_event(&mut self, ev: PointerEvent) -> Reaction {
        self.tex_sync();
        if self.modal.is_some() {
            return self.modal_pointer(ev);
        }
        if self.script.is_some() && self.tab == Tab::Resources && self.menu.is_none() {
            if let PointerEvent::Pressed(x, y, _) | PointerEvent::Wheel(x, y, _) = ev {
                if self.script_rects().all.contains(x, y) {
                    return self.script_pointer(ev);
                }
                if matches!(ev, PointerEvent::Pressed(..)) {
                    self.focus = Focus::List;
                }
            }
        }
        if let Some(menu) = self.menu {
            if let PointerEvent::Pressed(x, y, _) = ev {
                self.menu = None;
                if let Some(cmd) = self.menu_hit(menu, x, y) {
                    return self.run(cmd);
                }
                let a = self.areas();
                for (r, m) in [
                    (a.menu_file, Menu::File),
                    (a.menu_edit, Menu::Edit),
                    (a.menu_res, Menu::Res),
                    (a.menu_arrange, Menu::Arrange),
                ] {
                    if r.contains(x, y) && menu != m {
                        self.menu = Some(m);
                    }
                }
                return redraw();
            }
            // F6b (BUG-043): Eintrag unter der Maus hervorheben
            if let PointerEvent::Moved(x, y) = ev {
                return self.set_hover(self.hover_at(x, y));
            }
            return Reaction::default();
        }
        let a = self.areas();
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                self.pdrag = None;
                if a.close.contains(x, y) {
                    return self.guarded(After::Close);
                }
                if y < HEAD_H {
                    return Reaction {
                        start_drag: true,
                        ..Reaction::default()
                    };
                }
                if a.menu_file.contains(x, y) {
                    self.close_editor(true);
                    self.menu = Some(Menu::File);
                    return redraw();
                }
                if a.menu_edit.contains(x, y) {
                    self.close_editor(true);
                    self.menu = Some(Menu::Edit);
                    return redraw();
                }
                if a.menu_res.contains(x, y) {
                    self.close_editor(true);
                    self.menu = Some(Menu::Res);
                    return redraw();
                }
                if a.menu_arrange.contains(x, y) {
                    self.close_editor(true);
                    self.menu = Some(Menu::Arrange);
                    return redraw();
                }
                if a.scale.contains(x, y) {
                    self.next_preview_scale();
                    return redraw();
                }
                // BUG-081: Trennlinie ziehen verstellt die Breite der rechten Spalte
                if a.splitter.contains(x, y) {
                    self.split_drag = Some((x, a.right.w));
                    return redraw();
                }
                if self.editor.is_some() && a.panel().contains(x, y) {
                    return self.panel_pointer(x, y);
                }
                // BUG-081: Bildlaufleiste der linken Liste
                if let Some((track, thumb)) = self.list_bar().filter(|(t, _)| t.contains(x, y)) {
                    self.close_editor(true);
                    self.focus = Focus::List;
                    if thumb.contains(x, y) {
                        self.bar_drag = Some(y - thumb.y);
                    } else {
                        let page = self.list_rows() as isize;
                        let cur = self.list_scroll() as isize;
                        self.set_list_scroll(if y < thumb.y { cur - page } else { cur + page });
                    }
                    let _ = track;
                    return redraw();
                }
                if a.tab_tree.contains(x, y) {
                    self.tab = Tab::Tree;
                    self.focus = Focus::List;
                    return redraw();
                }
                if a.tab_res.contains(x, y) {
                    self.close_editor(true);
                    self.tab = Tab::Resources;
                    self.focus = Focus::List;
                    return redraw();
                }
                if a.filter.contains(x, y) {
                    self.close_editor(true);
                    self.focus = Focus::List;
                    if self.tab == Tab::Resources && a.res_filter().1.contains(x, y) {
                        return self.run(Cmd::ToggleUnused);
                    }
                    return redraw();
                }
                if a.list.contains(x, y) {
                    self.close_editor(true);
                    self.focus = Focus::List;
                    let i = ((y - a.list.y - 1) / ROW_H).max(0) as usize;
                    match self.tab {
                        Tab::Tree => {
                            let v = self.visible_tree();
                            if let Some(&k) = v.get(self.tree_scroll + i) {
                                let (depth, has) = self.model.as_ref().map_or((0, false), |m| {
                                    (m.tree[k].depth, m.tree[k].has_children)
                                });
                                let ex = a.list.x + 5 + depth as i32 * INDENT;
                                if has
                                    && (ex..ex + 14).contains(&x)
                                    && self.tree_filter.trim().is_empty()
                                {
                                    self.toggle(k);
                                }
                                self.select_entry(Some(k));
                                self.drag = Some(TreeDrag {
                                    from: k,
                                    start: (x, y),
                                    active: false,
                                    target: None,
                                });
                            }
                        }
                        Tab::Resources => {
                            let v = self.visible_resources();
                            if let Some(&k) = v.get(self.res_scroll + i) {
                                self.res_selected = Some(k);
                            }
                        }
                    }
                    return redraw();
                }
                if a.right.contains(x, y) {
                    self.close_editor(true);
                    let lines = self.inspector_lines();
                    let ia = self.insp_area();
                    if ia.contains(x, y) {
                        let i = self.insp_scroll + ((y - ia.y) / ROW_H) as usize;
                        match lines.get(i) {
                            Some(InspLine::Link(_, _, j)) => {
                                let j = j.clone();
                                self.jump(&j);
                            }
                            Some(l @ InspLine::Prop(_)) => {
                                self.insp_sel = l.key();
                                self.focus = Focus::Inspector;
                            }
                            _ => {}
                        }
                    }
                    return redraw();
                }
                if a.preview.contains(x, y) && self.tex_res().is_some() {
                    return self.tex_pointer(ev);
                }
                if a.preview.contains(x, y) && self.tab == Tab::Tree {
                    return self.preview_pointer(ev);
                }
                Reaction::default()
            }
            PointerEvent::Moved(x, _) if self.split_drag.is_some() => {
                let (x0, w0) = self.split_drag.unwrap_or((x, self.right_w));
                let w = Areas::with(self.size, w0 - (x - x0)).right.w;
                if w == self.right_w {
                    return Reaction::default();
                }
                self.right_w = w;
                redraw()
            }
            PointerEvent::Moved(_, y) if self.bar_drag.is_some() => {
                let Some((track, thumb)) = self.list_bar() else {
                    return Reaction::default();
                };
                let grab = self.bar_drag.unwrap_or(0);
                let max = self.list_len().saturating_sub(self.list_rows());
                let span = (track.h - thumb.h).max(1);
                let pos = (y - grab - track.y).clamp(0, span);
                let v = ((pos as usize * max + span as usize / 2) / span as usize) as isize;
                if v as usize == self.list_scroll() {
                    return Reaction::default();
                }
                self.set_list_scroll(v);
                redraw()
            }
            PointerEvent::Released(..) | PointerEvent::Cancel | PointerEvent::Left
                if self.split_drag.is_some() || self.bar_drag.is_some() =>
            {
                self.split_drag = None;
                self.bar_drag = None;
                redraw()
            }
            PointerEvent::Moved(..)
            | PointerEvent::Released(..)
            | PointerEvent::Cancel
            | PointerEvent::Left
                if self.pdrag.is_some() =>
            {
                self.preview_pointer(ev)
            }
            PointerEvent::Moved(x, y) => {
                if self.tex.as_ref().is_some_and(|t| t.drag.is_some()) {
                    return self.tex_pointer(ev);
                }
                let Some(d) = self.drag.clone() else {
                    // F6b (BUG-043): Rückmeldung unter der Maus, gezeichnet nur bei Wechsel
                    return self.set_hover(self.hover_at(x, y));
                };
                let active = d.active || (x - d.start.0).abs() + (y - d.start.1).abs() > 4;
                let target = if active {
                    self.drop_target(x, y, d.from)
                } else {
                    None
                };
                self.drag = Some(TreeDrag {
                    active,
                    target,
                    ..d
                });
                if active {
                    redraw()
                } else {
                    Reaction::default()
                }
            }
            PointerEvent::Released(_, _, PointerButton::Left) => {
                if self.tex.as_ref().is_some_and(|t| t.drag.is_some()) {
                    return self.tex_pointer(ev);
                }
                if let Some(d) = self.drag.take() {
                    if let (true, Some((t, place))) = (d.active, d.target) {
                        self.drop_move(d.from, t, place);
                    }
                    return redraw();
                }
                Reaction::default()
            }
            PointerEvent::Cancel | PointerEvent::Left => {
                let was = self.hover.take().is_some();
                if self.drag.take().is_some_and(|d| d.active) || was {
                    return redraw();
                }
                Reaction::default()
            }
            PointerEvent::DoubleClicked(x, y) => {
                // F6b (BUG-043): Doppelklick auf ein Bild öffnet den Textur-, auf ein Skript den
                // Skript-Editor (wie Eingabe)
                if a.list.contains(x, y) && self.tab == Tab::Resources {
                    let i = ((y - a.list.y - 1) / ROW_H).max(0) as usize;
                    let v = self.visible_resources();
                    let Some(&k) = v.get(self.res_scroll + i) else {
                        return Reaction::default();
                    };
                    self.res_selected = Some(k);
                    self.focus = Focus::List;
                    if self.tex.is_none() && self.tex_possible() {
                        return self.run(Cmd::EditTexture);
                    }
                    if self.script.is_none() && self.script_possible() {
                        self.open_script();
                    }
                    return redraw();
                }
                if a.list.contains(x, y) && self.tab == Tab::Tree {
                    self.drag = None;
                    if let Some(k) = self.selected {
                        if self.tree_filter.trim().is_empty() {
                            self.toggle(k);
                        }
                    }
                    return redraw();
                }
                if self.insp_area().contains(x, y)
                    && (self.tab == Tab::Tree || self.tex.is_some())
                    && self.editor.is_none()
                {
                    self.open_editor();
                    return redraw();
                }
                Reaction::default()
            }
            PointerEvent::Wheel(x, y, d) => {
                let steps = if d > 0.0 { -3isize } else { 3 };
                if a.list.contains(x, y) {
                    self.set_list_scroll(self.list_scroll() as isize + steps);
                    return redraw();
                }
                if self.editor.is_some() && a.panel().contains(x, y) {
                    if let Some(ed) = &mut self.editor {
                        let max = ed.options.len().saturating_sub(panel::LIST_ROWS);
                        ed.scroll = (ed.scroll as isize + steps).clamp(0, max as isize) as usize;
                    }
                    return redraw();
                }
                if a.right.contains(x, y) {
                    let max = self
                        .inspector_lines()
                        .len()
                        .saturating_sub(self.insp_rows_visible());
                    self.insp_scroll =
                        (self.insp_scroll as isize + steps).clamp(0, max as isize) as usize;
                    return redraw();
                }
                if a.preview.contains(x, y) && self.tex_res().is_some() {
                    return self.tex_pointer(ev);
                }
                if a.preview.contains(x, y) && self.tab == Tab::Tree {
                    let img = self
                        .current_form()
                        .and_then(|f| self.model.as_ref()?.forms[f].preview.as_ref())
                        .map(|p| (p.width() as i32, p.height() as i32));
                    if let Some((w, h)) = img {
                        let px = steps as i32 * 20;
                        let (sx, sy) = &mut self.preview_scroll;
                        if self.mods.shift {
                            *sx = (*sx + px).clamp(0, (w - a.preview.w).max(0));
                        } else {
                            *sy = (*sy + px).clamp(0, (h - a.preview.h).max(0));
                        }
                        return redraw();
                    }
                }
                Reaction::default()
            }
            _ => Reaction::default(),
        }
    }

    /// Neue Rückmeldung unter der Maus; neu zeichnen nur bei Wechsel (F6b, BUG-043).
    fn set_hover(&mut self, h: Option<Hover>) -> Reaction {
        if h == self.hover {
            return Reaction::default();
        }
        self.hover = h;
        redraw()
    }

    /// Was unter (`x`, `y`) hervorgehoben wird: Menüeintrag, Knopf im Kopf, Zeile in Liste
    /// bzw. Inspektor, Element der Vorschau (F6b, BUG-043).
    pub(super) fn hover_at(&self, x: i32, y: i32) -> Option<Hover> {
        if self.modal.is_some() {
            return None;
        }
        if let Some(m) = self.menu {
            let (_, items) = self.menu_rects(m);
            return items
                .into_iter()
                .find(|(c, r)| c.is_some_and(|c| self.enabled(c)) && r.contains(x, y))
                .map(|(_, r)| Hover::Row(r));
        }
        let a = self.areas();
        for r in [
            a.close,
            a.menu_file,
            a.menu_edit,
            a.menu_res,
            a.menu_arrange,
            a.tab_tree,
            a.tab_res,
            a.splitter,
        ] {
            if r.contains(x, y) {
                return Some(Hover::Button(r));
            }
        }
        if let Some((track, thumb)) = self.list_bar().filter(|(t, _)| t.contains(x, y)) {
            let _ = track;
            return thumb.contains(x, y).then_some(Hover::Button(thumb));
        }
        if self.script.is_some()
            && self.tab == Tab::Resources
            && self.script_rects().all.contains(x, y)
        {
            return None;
        }
        if a.list.contains(x, y) {
            let i = ((y - a.list.y - 1) / ROW_H).max(0) as usize;
            let len = match self.tab {
                Tab::Tree => self.visible_tree().len().saturating_sub(self.tree_scroll),
                Tab::Resources => self
                    .visible_resources()
                    .len()
                    .saturating_sub(self.res_scroll),
            };
            return (i < len).then(|| {
                Hover::Row(Rect::new(
                    a.list.x + 1,
                    a.list.y + 1 + i as i32 * ROW_H,
                    self.list_row_w(),
                    ROW_H,
                ))
            });
        }
        if self.editor.is_some() && a.panel().contains(x, y) {
            return None;
        }
        let ia = self.insp_area();
        if ia.contains(x, y) {
            let i = ((y - ia.y) / ROW_H) as usize;
            let n = self
                .inspector_lines()
                .len()
                .saturating_sub(self.insp_scroll);
            return (i < n)
                .then(|| Hover::Row(Rect::new(ia.x, ia.y + i as i32 * ROW_H, ia.w, ROW_H)));
        }
        if a.preview.contains(x, y) && self.tab == Tab::Tree && self.tex_res().is_none() {
            let fi = self.current_form()?;
            let (ox, oy) = self.preview_origin();
            let m = self.model.as_ref()?;
            let node = m.node_at(fi, x - ox, y - oy)?;
            let r = m.forms[fi].form.as_ref().ok()?.nodes()[node].rect;
            return Some(Hover::Element(Rect::new(r.x + ox, r.y + oy, r.w, r.h)));
        }
        None
    }

    /// Ziel beim Ziehen im Baum: Zeile unter dem Zeiger, oberes/unteres Viertel davor/dahinter,
    /// sonst hinein.
    fn drop_target(&self, x: i32, y: i32, from: usize) -> Option<(usize, Place)> {
        let a = self.areas();
        if !a.list.contains(x, y) {
            return None;
        }
        let rel = y - a.list.y - 1;
        let i = (rel / ROW_H).max(0) as usize;
        let k = *self.visible_tree().get(self.tree_scroll + i)?;
        if k == from {
            return None;
        }
        let m = self.model.as_ref()?;
        let t = m.tree.get(k)?;
        let f = m.tree.get(from)?;
        if t.form != f.form || f.is_form() {
            return None;
        }
        let off = rel - i as i32 * ROW_H;
        let place = if t.is_form() {
            Place::Into
        } else if off < ROW_H / 4 {
            Place::Before
        } else if off >= ROW_H * 3 / 4 {
            Place::After
        } else {
            Place::Into
        };
        Some((k, place))
    }

    /// Taste mit eingegebenem Text.
    pub fn key_event(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        self.tex_sync();
        if self.modal.is_some() {
            return self.modal_key(k, text);
        }
        if let Some(menu) = self.menu {
            return self.menu_key(menu, k);
        }
        if self.focus == Focus::Code && self.script.is_some() && self.tab == Tab::Resources {
            return self.script_key(k, text);
        }
        if self.mods.ctrl {
            let c = match k {
                Some(Key::Char(c)) => c.to_ascii_lowercase(),
                _ => return Reaction::default(),
            };
            let cmd = match (c, self.mods.shift) {
                ('o', _) => Cmd::Open,
                ('s', false) => Cmd::Save,
                ('s', true) => Cmd::SaveAs,
                ('q', _) | ('w', _) => Cmd::Quit,
                ('z', false) => Cmd::Undo,
                ('z', true) | ('y', _) => Cmd::Redo,
                ('d', _) => Cmd::Duplicate,
                ('n', true) => Cmd::NewForm,
                ('n', false) => Cmd::NewSkin,
                ('c', false) => Cmd::Copy,
                ('x', false) => Cmd::Cut,
                ('v', false) => Cmd::Paste,
                ('g', false) => Cmd::ToggleGrid,
                ('i', _) => Cmd::Import,
                ('t', _) => Cmd::EditTexture,
                ('h', _) => Cmd::NewHandler,
                ('+', _) | ('=', _) | ('-', _) | ('p', _) if self.tex.is_some() => {
                    return self.tex_key(k).unwrap_or_default();
                }
                ('e', false) => Cmd::Export,
                ('e', true) => Cmd::ExportAll,
                _ => return Reaction::default(),
            };
            return self.run(cmd);
        }
        if self.focus == Focus::Edit && self.editor.is_some() {
            return self.panel_key(k, text);
        }
        if self.focus == Focus::Preview && self.tab == Tab::Tree {
            if let Some(r) = self.preview_key(k) {
                return r;
            }
        }
        if self.focus == Focus::Inspector && self.tab == Tab::Tree {
            match k {
                Some(Key::Up) => self.insp_move(-1),
                Some(Key::Down) => self.insp_move(1),
                Some(Key::PageUp) => self.insp_move(-(self.insp_rows_visible() as isize)),
                Some(Key::PageDown) => self.insp_move(self.insp_rows_visible() as isize),
                Some(Key::Home) => self.insp_move(-100_000),
                Some(Key::End) => self.insp_move(100_000),
                Some(Key::Enter) | Some(Key::F2) => self.open_editor(),
                Some(Key::Delete) => self.reset_selected_row(),
                Some(Key::Insert) => return self.run(Cmd::NewElement),
                Some(Key::Tab) | Some(Key::Escape) => self.focus = Focus::List,
                _ => return Reaction::default(),
            }
            return redraw();
        }
        if self.focus == Focus::Inspector && self.tab == Tab::Resources {
            match k {
                Some(Key::Up) => self.insp_move(-1),
                Some(Key::Down) => self.insp_move(1),
                Some(Key::Home) => self.insp_move(-100_000),
                Some(Key::End) => self.insp_move(100_000),
                Some(Key::Enter) | Some(Key::F2) => {
                    let lines = self.inspector_lines();
                    match self.insp_index(&lines).and_then(|i| lines.get(i)) {
                        Some(InspLine::Link(_, _, j)) => {
                            let j = j.clone();
                            self.jump(&j);
                        }
                        Some(InspLine::Prop(_)) => self.open_editor(),
                        _ => {}
                    }
                }
                Some(Key::Tab) | Some(Key::Escape) => self.focus = Focus::List,
                _ => return Reaction::default(),
            }
            return redraw();
        }
        // Liste
        if self.tab == Tab::Resources {
            if let Some(r) = self.tex_key(k) {
                return r;
            }
        }
        if self.mods.alt && self.tab == Tab::Tree {
            let cmd = match k {
                Some(Key::Up) => Cmd::MoveUp,
                Some(Key::Down) => Cmd::MoveDown,
                Some(Key::Left) => Cmd::Outdent,
                Some(Key::Right) => Cmd::Indent,
                _ => return Reaction::default(),
            };
            return self.run(cmd);
        }
        match k {
            Some(Key::Up) => self.move_selection(-1, None),
            Some(Key::Down) => self.move_selection(1, None),
            Some(Key::PageUp) => self.move_selection(-(self.list_rows() as isize), None),
            Some(Key::PageDown) => self.move_selection(self.list_rows() as isize, None),
            Some(Key::Home) => self.move_selection(0, Some(true)),
            Some(Key::End) => self.move_selection(0, Some(false)),
            Some(Key::Left) if self.tab == Tab::Tree => self.left_right(false),
            Some(Key::Right) if self.tab == Tab::Tree => self.left_right(true),
            Some(Key::Enter) if self.tab == Tab::Tree => {
                if let Some(s) = self.selected {
                    if self.tree_filter.trim().is_empty() {
                        self.toggle(s);
                    }
                }
            }
            Some(Key::Insert) if self.tab == Tab::Tree => return self.run(Cmd::NewElement),
            Some(Key::Delete) if self.tab == Tab::Tree => {
                let form = self
                    .selected
                    .and_then(|s| self.model.as_ref()?.tree.get(s))
                    .is_some_and(|e| e.is_form());
                return self.run(if form { Cmd::DeleteForm } else { Cmd::Delete });
            }
            Some(Key::F2) if self.tab == Tab::Tree => return self.run(Cmd::Rename),
            Some(Key::Insert) => return self.run(Cmd::Import),
            Some(Key::Delete) => return self.run(Cmd::ResDelete),
            Some(Key::F2) => return self.run(Cmd::ResRename),
            Some(Key::Enter) if self.tex.is_none() && self.tex_possible() => {
                return self.run(Cmd::EditTexture);
            }
            Some(Key::Enter) if self.script_possible() => {
                self.open_script();
            }
            Some(Key::F4) => {
                self.close_editor(true);
                self.tab = match self.tab {
                    Tab::Tree => Tab::Resources,
                    Tab::Resources => Tab::Tree,
                };
            }
            Some(Key::Tab) if self.model.is_some() => {
                self.focus = Focus::Inspector;
                let lines = self.inspector_lines();
                if self.insp_index(&lines).is_none() {
                    self.insp_move(0);
                }
            }
            Some(Key::Backspace) => {
                if self.filter_mut().pop().is_none() {
                    return Reaction::default();
                }
                self.filter_changed();
            }
            Some(Key::Escape) => {
                if self.filter_mut().is_empty() {
                    return Reaction::default();
                }
                self.filter_mut().clear();
                self.filter_changed();
            }
            _ => match text {
                Some(t) => {
                    self.filter_mut().push_str(t);
                    self.filter_changed();
                }
                None => return Reaction::default(),
            },
        }
        redraw()
    }

    /// Fenstertitel („*“ bei ungespeicherten Änderungen).
    pub fn title(&self) -> String {
        match &self.model {
            Some(m) => {
                let mut file = m
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if self.dirty() {
                    file.push('*');
                }
                trf("title.file", &[("file", &file)])
            }
            None => tr("title").to_owned(),
        }
    }

    /// Zustand als Text (Testzugang `JAM_SKIN_EDITOR_STATE`).
    pub fn state_text(&self) -> String {
        let mut s = String::new();
        if let Some(m) = &self.model {
            s.push_str(&format!("file={}\n", m.path.display()));
            s.push_str(&self.preview_state());
        }
        s.push_str(&format!(
            "tab={}\nfilter={}\nfocus={:?}\ndirty={}\ntitle={}\n",
            if self.tab == Tab::Tree {
                "tree"
            } else {
                "resources"
            },
            match self.tab {
                Tab::Tree => &self.tree_filter,
                Tab::Resources => &self.res_filter,
            },
            self.focus,
            self.dirty(),
            self.title()
        ));
        if let Some(l) = self.history.undo_label() {
            s.push_str(&format!("undo={l}\n"));
        }
        if let Some(l) = self.history.redo_label() {
            s.push_str(&format!("redo={l}\n"));
        }
        if let Some(i) = &self.info {
            s.push_str(&format!("info={i}\n"));
        }
        if let Some(i) = &self.message {
            s.push_str(&format!("message={i}\n"));
        }
        if let (Some(m), Some(k)) = (&self.model, self.selected) {
            if let Some(e) = m.tree.get(k) {
                s.push_str(&format!(
                    "selected={}/{}/{}\n",
                    m.forms[e.form].name, e.name, e.class
                ));
            }
        }
        if let (Some(m), Some(k)) = (&self.model, self.res_selected) {
            if let Some(r) = m.resources.get(k) {
                s.push_str(&format!("resource={}\n", r.name));
            }
        }
        if let Some(r) = &self.insp_sel {
            s.push_str(&format!("row={r}\n"));
        }
        if let Some(e) = &self.editor {
            s.push_str(&format!(
                "editor={}|{}|{}\n",
                e.label,
                e.fields.join(","),
                e.error.as_deref().unwrap_or("")
            ));
        }
        if let Some(m) = &self.modal {
            s.push_str(&format!("modal={}\n", modal_name(m)));
        }
        s.push_str(&format!("visible={}\n", self.visible_tree().len()));
        s.push_str(&self.tex_state());
        s.push_str(&self.script_state());
        if let Some(m) = &self.model {
            s.push_str(&format!("unused_only={}\n", self.res_unused_only));
            for r in &m.resources {
                let state = if !r.uses.is_empty() {
                    "used"
                } else if r.possibly.is_some() {
                    "possibly"
                } else {
                    "unused"
                };
                s.push_str(&format!("res={}|{}|{state}\n", r.name, kind_label(r.kind)));
            }
        }
        let lines = self.inspector_lines();
        let ia = self.insp_area();
        for (i, l) in lines.iter().enumerate() {
            match l {
                InspLine::Title(t) => s.push_str(&format!("title={t}\n")),
                InspLine::Text(k, v) => s.push_str(&format!("text={k}|{v}\n")),
                InspLine::Link(k, v, _) => s.push_str(&format!("link={k}|{v}\n")),
                InspLine::Prop(r) => {
                    s.push_str(&format!(
                        "prop={}|{}|{}|{}|{}\n",
                        r.name,
                        tr(r.kind.key()),
                        r.value.as_deref().unwrap_or("-"),
                        default_text(&r.default).0,
                        if r.deviates { "abweichend" } else { "" }
                    ));
                    let vis = self.insp_rows_visible();
                    if i >= self.insp_scroll && i < self.insp_scroll + vis {
                        let y = ia.y + (i - self.insp_scroll) as i32 * ROW_H + ROW_H / 2;
                        s.push_str(&format!("rowy={}|{y}\n", r.name));
                    }
                }
            }
        }
        s
    }

    fn write_state(&self) {
        if let Some(p) = &self.state_file {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, self.state_text()).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

fn redraw() -> Reaction {
    Reaction {
        redraw: true,
        ..Reaction::default()
    }
}

fn modal_name(m: &Modal) -> &'static str {
    match m {
        Modal::Prompt {
            purpose: PromptFor::NewForm,
            ..
        } => "newform",
        Modal::Prompt { .. } => "rename",
        Modal::NewElement { .. } => "newelement",
        Modal::Confirm { .. } => "confirm",
        Modal::Conflict { .. } => "conflict",
        Modal::Report { .. } => "report",
        Modal::ConfirmDelete { .. } => "confirmdelete",
        Modal::Ask { .. } => "ask",
        Modal::Unused { .. } => "unused",
    }
}

fn section_title(s: &Section) -> String {
    if s.title.starts_with("group.") {
        tr(&s.title).to_owned()
    } else {
        s.title.clone()
    }
}

/// Anzeige der Vorgabe; `true` = Wert aus der Spec (sonst gedämpft).
pub fn default_text(d: &Dflt) -> (String, bool) {
    match d {
        Dflt::Unknown => (tr("default.unknown").to_owned(), false),
        Dflt::Known { text, ocr, .. } => {
            let t = if text.is_empty() {
                tr("default.empty").to_owned()
            } else {
                text.clone()
            };
            if *ocr {
                (format!("{t} {}", tr("default.ocr")), false)
            } else {
                (t, true)
            }
        }
    }
}

/// Art einer Ressource für die Anzeige.
/// BUG-111: Zeile eines Glieds der Kette (Text, Sprungziel).
fn chain_line(step: &crate::model::ChainStep, image: Option<usize>) -> (String, Option<usize>) {
    use crate::model::ChainStep as S;
    use jam_skin_format::ResourceKind as R;
    match step {
        S::Entry { id, class, attrs } => {
            let mut extra = vec![class.clone()];
            extra.extend(attrs.iter().map(|(k, v)| format!("{k}={v}")));
            (
                trf(
                    "insp.chain.entry",
                    &[("id", id), ("info", &extra.join(", "))],
                ),
                image,
            )
        }
        S::Image {
            name,
            index: Some(i),
        } => (format!("{name} ({})", kind_label(R::Image)), Some(*i)),
        S::Image { name, index: None }
        | S::Variant {
            name, index: None, ..
        } => (trf("insp.chain.missing", &[("name", name)]), None),
        S::ImageSet { name, index } => (
            format!("{name} ({})", kind_label(R::ImageSet)),
            Some(*index),
        ),
        S::Variant {
            dpi,
            name,
            index: Some(i),
        } => (
            trf(
                "insp.chain.variant",
                &[("dpi", &dpi.to_string()), ("name", name)],
            ),
            Some(*i),
        ),
    }
}

pub fn kind_label(k: jam_skin_format::ResourceKind) -> &'static str {
    use jam_skin_format::ResourceKind as R;
    match k {
        R::Image => tr("kind.image"),
        R::ImageSet => tr("kind.imageset"),
        R::Layout => tr("kind.layout"),
        R::Font => tr("kind.font"),
        R::Bitmap => tr("kind.bitmap"),
        R::Language => tr("kind.language"),
        R::Script => tr("kind.script"),
        R::Unknown(_) | R::Unclassified => tr("kind.other"),
    }
}

impl WindowContent for Editor {
    fn title(&self) -> String {
        Editor::title(self)
    }

    fn initial_size(&self) -> (u32, u32) {
        SIZE
    }

    fn min_size(&self) -> (u32, u32) {
        MIN_SIZE
    }

    fn max_size(&self) -> (Option<u32>, Option<u32>) {
        (None, None)
    }

    fn render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.size = size;
        self.update_scaled_preview();
        let s = self.draw(size);
        self.write_state();
        s
    }

    fn tick_interval(&self) -> Option<Duration> {
        let anim = self
            .tex_interval()
            .map(|ms| Duration::from_millis(u64::from(ms)));
        let choose = self.chooser.as_ref().map(|_| Duration::from_millis(100));
        match (anim, choose) {
            (Some(a), Some(c)) => Some(a.min(c)),
            (a, c) => a.or(c),
        }
    }

    fn tick(&mut self) -> bool {
        let anim = self.tex_tick();
        let res = match &self.chooser {
            Some(c) => c.rx().try_recv(),
            None => return anim,
        };
        let choice = match res {
            Ok(c) => c,
            Err(TryRecvError::Empty) => return anim,
            Err(TryRecvError::Disconnected) => {
                self.chooser = None;
                return false;
            }
        };
        let which = self.chooser.take();
        match (which, choice) {
            (Some(Chooser::Open(_)), Choice::Chosen(paths)) => {
                if let Some(p) = paths.first() {
                    self.open(p);
                }
                true
            }
            (Some(Chooser::SaveAs(_, then)), Choice::Chosen(paths)) => {
                if let Some(p) = paths.first() {
                    let p = ops::with_skin_extension(p);
                    if self.write_to(&p).is_ok() {
                        if let Some(then) = then {
                            let _ = self.proceed(then);
                        }
                    }
                }
                true
            }
            (Some(Chooser::ExportAcs5(_)), Choice::Chosen(paths)) => {
                if let Some(p) = paths.first() {
                    let _ = self.export_acs5_to(&ops::with_acs5_extension(p));
                }
                true
            }
            (Some(Chooser::Import(_)), Choice::Chosen(paths)) => {
                self.import_files(&paths);
                true
            }
            (Some(Chooser::Replace(_, idx)), Choice::Chosen(paths)) => {
                if let Some(p) = paths.first() {
                    self.replace_from(idx, p);
                }
                true
            }
            (Some(Chooser::Export(_, idx, png)), Choice::Chosen(paths)) => {
                if let Some(p) = paths.first() {
                    self.export_to(idx, png, p);
                }
                true
            }
            (Some(Chooser::Variant(_, idx, dpi)), Choice::Chosen(paths)) => {
                if let Some(p) = paths.first() {
                    self.import_variant_file(idx, dpi, p);
                }
                true
            }
            (Some(Chooser::ExportAll(_, png)), Choice::Chosen(paths)) => {
                if let Some(p) = paths.first() {
                    self.export_all_to(png, p);
                }
                true
            }
            (_, Choice::Cancelled) => false,
            (_, Choice::Unavailable(msg)) => {
                self.message = Some(msg);
                true
            }
            (None, _) => false,
        }
    }

    fn pointer(&mut self, event: PointerEvent) -> Reaction {
        self.pointer_event(event)
    }

    fn dropped(&mut self, paths: Vec<PathBuf>) -> Reaction {
        // Skins öffnen, alle anderen Dateien als Ressourcen importieren (Z3)
        if let Some(p) = paths.iter().find(|p| is_skin_file(p)) {
            return self.guarded(After::Open(p.clone()));
        }
        if paths.is_empty() || self.model.is_none() {
            return Reaction::default();
        }
        self.import_files(&paths);
        redraw()
    }

    fn wants_text(&self) -> bool {
        true
    }

    fn text_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        self.key_event(k, text)
    }

    fn key(&mut self, k: Key) -> Reaction {
        self.key_event(Some(k), None)
    }

    fn modifiers(&mut self, m: KeyModifiers) {
        self.mods = m;
    }

    fn close_requested(&mut self) -> Reaction {
        self.guarded(After::Close)
    }

    fn edge_hit(&self, key: Option<u64>, x: i32, y: i32) -> Option<EdgeHit> {
        if key.is_some() {
            return None;
        }
        // nur am Rand (4 px), sonst Ereignis an den Inhalt
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        if x >= 4 && y >= 4 && x < w - 4 && y < h - 4 {
            return None;
        }
        match dock::edge_hit(self.size, Insets::default(), x, y, (true, true)) {
            Some(EdgeHit::Move) => None,
            e => e,
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_edit;
#[cfg(test)]
mod tests_f6b;
#[cfg(test)]
mod tests_res;
#[cfg(test)]
mod tests_script;
#[cfg(test)]
mod tests_tex;
#[cfg(test)]
mod tests_z6;
