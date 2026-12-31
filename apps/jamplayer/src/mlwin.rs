//! Musikbibliothek im Skin (W2, `skin-library.md` v0.1): Formular `MusicLibraryFrame` als
//! eigenes Fenster mit Gruppierungsbaum (`MLGroupingTree`), Tabelle (`MLTable`), Datenquellen
//! (`TabControl` an `prvMusicLibraryManager.DataSources`), Gruppierungswahl
//! (`prvMusicLibraryManager.GroupingPresets`) und Schnellsuche (`SearchEdit`).
//!
//! - Öffnen/Schließen: Hauptmenü „Musikbibliothek“ (Haken), Strg+M (belegbar), Knöpfe an
//!   `MusicLibraryFrame.Visible`. Lage, Größe, offen/zu, Teiler und Gruppierung stehen in der
//!   Sitzung.
//! - Datenquellen „Lokale Dateien“ (jam-library) und „Lesezeichen“ (Sitzung) (§2).
//! - Gruppierungen nach [`GROUPINGS`]; der Baum zeigt die Gruppen der Abfrage-API, die Zelle
//!   „*“ wählt alle. Die Tabelle zeigt den gewählten Knoten, gefiltert wie die Schnellsuche der
//!   Playlist (`skin-list-controls.md` §3.8: Teilzeichenkette von Titel, Interpret, Album oder
//!   Dateiname).
//! - Bedienung (§3): Klick wählt (Strg/Umschalt wie in der Playlist), Doppelklick bzw. Eingabe
//!   fügt zur aktiven Playlist hinzu und spielt; Ziehen in die Playlist fügt an der Ablagestelle
//!   ein; Rechtsklick öffnet das Kontextmenü; Entf entfernt nach Nachfrage aus der Bibliothek
//!   (nicht von der Platte); `acMLAddFiles` nimmt einen Ordner auf.
//! - Teiler eines `LayoutSplitView` lässt sich ziehen [Vorschlag, Rückfrage 222].
//! - Bibliothek mit Inhalt (X6, `skin-list-controls.md` §3.10): bei „Keine Gruppierung“ zeigt
//!   die linke Liste „(alle anzeigen)“ (anfangs gewählt) und je Musikordner einen Eintrag, der
//!   die Tabelle auf den Ordner beschränkt. Der Buchstabenindex hat nach „*“ je Anfangsbuchstabe
//!   der oberen Ebene der linken Liste eine Zelle; sie beschränkt die linke Liste. Ohne
//!   Gruppierung kommen die Buchstaben von den Interpreten der Titel und beschränken die
//!   Tabelle (F6b, BUG-041, Rückfrage 417). Die Tabelle ist nach
//!   Dateipfad sortiert, Spalte „#“ ist die Titelnummer.

use jam_session::state::{LibraryRangeFilter, LibraryTextFilter};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jam_library::{Filter, GroupBy, Library, Sort, SortKey, Track};
use jam_render::window::{
    ExtraSpec, Key, KeyModifiers, PointerButton, PointerEvent, PopupEnv, Reaction, WindowContent,
};
use jam_render::Rect;
use jam_skin_engine::menu::{Mark, MenuItem, MenuStack, Toggle};
use jam_skin_engine::SearchTarget;
use jam_skin_engine::{
    LibraryHit, LibraryView, MenuRequest, PopupMenu, TreeNode, DRAG_THRESHOLD, ML_COLUMNS,
};

use super::formwins::SkinPane;
use super::{form_pointer, shown_playlist, FormWindow};
use crate::i18n::{tr, trf};
use crate::textedit::TextEdit;

/// Name des Formulars.
pub const ML_FORM: &str = "MusicLibraryFrame";
/// Fensterschlüssel.
pub const ML_KEY: u64 = 7;

/// Gruppierungsvorlagen (`GroupingPresets`, §2): Sprachschlüssel und Ebenen des Baums. Der
/// Index ist `MLTable.GroupMode` [UNBESTÄTIGT, Rückfrage 223].
pub const GROUPINGS: [(&str, &[GroupBy]); 7] = [
    ("ml.group.none", &[]),
    ("ml.group.artist", &[GroupBy::Artist]),
    ("ml.group.artist_album", &[GroupBy::Artist, GroupBy::Album]),
    ("ml.group.album", &[GroupBy::Album]),
    ("ml.group.genre", &[GroupBy::Genre]),
    ("ml.group.year", &[GroupBy::Year]),
    ("ml.group.folder", &[GroupBy::Folder]),
];

/// Datenquellen (§2): Lokale Dateien, Lesezeichen.
pub const SOURCES: [&str; 2] = ["ml.source.local", "ml.source.bookmarks"];

/// Aktionen des Fensters (an [`super::ACTIONS`] angehängt).
pub const ML_ACTIONS: &[&str] = &[
    "MusicLibraryFrame.Visible",
    "acMLAddFiles",
    "acMLTableDeleteSelected",
    "acMLGroupingTreeDeleteSelected",
    "acMLTableFileFolder",
    "acMLPlaySelectedFiles",
    "acMLSendFilesToActivePlaylist",
    "acMLTableFocusedItemShowQTE",
    "prvMusicLibraryManager.GroupingPresets",
    "MLTable.QuickSearch",
    // H5c (Antwort 451 Nr. 3): Einlesen abbrechen; Gruppierung wählen [UNBESTÄTIGT,
    // Rückfrage 457]
    "prvMusicLibraryManager.BackgroundTaskCancelAction",
    "MLTable.GroupMode",
];

/// Höchstens so oft wird während des Einlesens neu aufgebaut.
const REBUILD_EVERY: Duration = Duration::from_millis(500);
/// Bildlauf je Raste: Zeilen bzw. Pixel (Umschalt: waagerecht).
const WHEEL_ROWS: f64 = 3.0;
const WHEEL_PIXELS: f64 = 40.0;

/// Menüs der Bibliothek.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlMenu {
    /// Kontextmenü der Tabelle bzw. des Baums
    Context,
    /// Gruppierungsvorlagen
    Grouping,
    /// Nachfrage vor dem Entfernen dieser Dateien
    AskRemove(Vec<PathBuf>),
    /// BUG-102: Nachfrage vor dem Entfernen dieser Lesezeichen (Nummern in der Sitzung)
    AskRemoveBookmarks(Vec<usize>),
    /// N6: Filter der Spalte (Index in `ML_COLUMNS`)
    Filter(usize),
}

/// Laufender Druck im Fenster.
#[derive(Debug, Clone, PartialEq)]
enum Press {
    /// Teiler des SplitView `node` wird gezogen: Druckpunkt und Größe beim Druck
    Splitter {
        node: usize,
        at: (i32, i32),
        size: i32,
        vertical: bool,
    },
    /// Druck auf Zeile `row`; `deferred` = Auswahl erst beim Loslassen ohne Ziehen
    Row {
        row: usize,
        at: (i32, i32),
        deferred: bool,
        dragging: bool,
    },
    /// Druck auf einen Baumknoten (Ziehen in die Playlist)
    Node { at: (i32, i32), dragging: bool },
    /// Schieber einer eingebauten Bildlaufleiste der Tabelle bzw. des Baums (BUG-087) wird
    /// gezogen; Griffpunkt im Schieber (F6b, BUG-040)
    Bar { bar: BarKind, grab: i32 },
    /// BUG-090: Grenze rechts von Spalte `col` wird gezogen: Druckpunkt (x) und Breite beim Druck
    Column { col: usize, at: i32, width: i32 },
}

/// Eingebaute Bildlaufleiste der Bibliothek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BarKind {
    /// Tabelle senkrecht (Zeilen)
    TableV,
    /// Tabelle waagerecht (Pixel)
    TableH,
    /// Baum senkrecht (Knoten, BUG-087)
    TreeV,
}

impl BarKind {
    fn vertical(self) -> bool {
        self != BarKind::TableH
    }

    fn of(self, m: &jam_skin_engine::LibraryMetrics) -> Option<jam_skin_engine::LibraryBar> {
        match self {
            BarKind::TableV => m.vbar,
            BarKind::TableH => m.hbar,
            BarKind::TreeV => m.tree_vbar,
        }
    }
}

/// Filter eines Eintrags der linken Liste: Gruppen und/oder Musikordner (X6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeFilter {
    pub within: Vec<(GroupBy, String)>,
    pub under: Option<PathBuf>,
}

/// Anfangsbuchstabe eines Eintrags der linken Liste für den Index (erstes Zeichen, das
/// Buchstabe oder Ziffer ist, groß geschrieben; X6, Rückfrage 268).
pub fn index_letter(label: &str) -> Option<String> {
    label
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
}

/// Indexbuchstabe des Interpreten eines Titels (ohne Interpret: der von „(unbekannt)“, wie
/// in der Gruppierung nach Interpret; F6b, BUG-041).
fn artist_letter(t: &Track) -> Option<String> {
    index_letter(&label_or_unknown(&t.tags.artist))
}

/// Lesezeichen als Zeile des Reiters „Lesezeichen“ (BUG-100/101: auch Adressen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkRow {
    /// Nummer in der Sitzung
    pub index: usize,
    /// Datei bzw. Adresse (als Pfad)
    pub path: PathBuf,
    pub name: String,
    /// Kennzeichen der Art (W-3), in der Spalte „Labels“
    pub kind: String,
}

/// Zustand der Bibliothek im Fenster (unabhängig vom Skin).
pub struct MlState {
    /// Gewählte Gruppierung (Index in [`GROUPINGS`]).
    pub grouping: usize,
    /// Datenquelle (Index in [`SOURCES`]).
    pub source: usize,
    /// Gewählter Knoten (`None` = „*“), mit seinem Filter (bleibt beim Neuaufbau).
    pub node: Option<usize>,
    node_filter: Option<NodeFilter>,
    /// Filter je Baumknoten.
    nodes: Vec<NodeFilter>,
    /// Gewählter Buchstabe des Index (`None` = „*“, X6).
    pub letter: Option<String>,
    /// Dateien der Tabellenzeilen.
    pub paths: Vec<PathBuf>,
    /// BUG-102: Reiter „Lesezeichen“: Nummer des Lesezeichens je Tabellenzeile
    pub bookmark_rows: Vec<usize>,
    /// Text der Schnellsuche der Tabelle (`MLTable.QuickSearch`).
    pub search: TextEdit,
    /// BUG-119: Text der Schnellsuche des Gruppierungsbaums (`MLGroupingTree.QuickSearch`).
    pub tree_search: TextEdit,
    /// Gezeigter Inhalt.
    pub view: LibraryView,
    /// Anker für Umschalt+Klick.
    anchor: Option<usize>,
    /// Kennung des aufgebauten Inhalts und Zeitpunkt.
    built: Option<(BuildKey, Instant)>,
    /// Lage des Teilers (Größe des Nicht-Client-Kinds), aus der Sitzung bzw. gezogen.
    pub split: Option<i32>,
    /// Fenstergröße (zuletzt gezeichnet).
    pub size: Option<(u32, u32)>,
    press: Option<Press>,
    /// Gewünschtes Menü und Lage im Fenster.
    pub menu_request: Option<(MlMenu, (i32, i32))>,
    /// Nachfrage im offenen Menü (Dateien zum Entfernen).
    ask: Option<Vec<PathBuf>>,
    /// BUG-102: Nachfrage im offenen Menü (Lesezeichen zum Entfernen).
    ask_bookmarks: Option<Vec<usize>>,
    /// Letzte Mauslage im Fenster.
    mouse: (i32, i32),
    /// N0: eingebettet – das letzte Mausereignis war keines der Bibliothek (das Hauptfenster
    /// behandelt es weiter)
    pub unhandled: bool,
    /// N6 (`skin-library.md` v0.2 §3a): Sortierung und Filter je Ansicht (Quelle, Gruppierung)
    pub columns: BTreeMap<(usize, usize), ColumnState>,
    /// BUG-090: Spaltenbreiten je Ansicht (Quelle, Gruppierung); Spalte → Breite
    pub widths: BTreeMap<(usize, usize), BTreeMap<usize, i32>>,
    /// N6: Zellen aller Zeilen der Ansicht vor den Spaltenfiltern (Werte für das Filtermenü)
    unfiltered: Arc<Vec<Vec<String>>>,
    /// N6: Spalte und Werte des offenen Filtermenüs (Reihenfolge der Kästchen)
    filter_menu: Option<(usize, Vec<String>)>,
    /// N6: angehakte Kästchen beim zuletzt gewählten Menübefehl
    pub menu_checked: Vec<String>,
    /// W-7: offener Dialog „Filter“ (Text- bzw. Bereichsfilter)
    pub filter_pane: Option<crate::filterwin::FilterPane>,
}

/// N6: Sortierung und Spaltenfilter einer Ansicht.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColumnState {
    /// Sortierspalte und absteigend; `None` = Vorgabe der Ansicht
    pub sort: Option<(usize, bool)>,
    /// je Spalte die abgewählten Werte (neue Werte bleiben sichtbar)
    pub hidden: BTreeMap<usize, BTreeSet<String>>,
    /// W-7: Textfilter je Spalte (Titel, Album, Interpret)
    pub text: BTreeMap<usize, LibraryTextFilter>,
    /// W-7: Bereichsfilter je Spalte (Jahr, Zuletzt gespielt)
    pub ranges: BTreeMap<usize, LibraryRangeFilter>,
}

impl ColumnState {
    /// Irgendein Spaltenfilter aktiv?
    pub fn any_filter(&self) -> bool {
        !self.filtered_columns().is_empty()
    }

    /// Spalten mit aktivem Filter (aufsteigend).
    pub fn filtered_columns(&self) -> Vec<usize> {
        let mut v: BTreeSet<usize> = BTreeSet::new();
        v.extend(
            self.hidden
                .iter()
                .filter(|(_, h)| !h.is_empty())
                .map(|(c, _)| *c),
        );
        v.extend(
            self.text
                .iter()
                .filter(|(_, f)| !f.is_empty())
                .map(|(c, _)| *c),
        );
        v.extend(
            self.ranges
                .iter()
                .filter(|(_, f)| !f.is_empty())
                .map(|(c, _)| *c),
        );
        v.into_iter().collect()
    }

    /// Passt die Zeile `cells` zu allen Spaltenfiltern (UND zwischen den Spalten)?
    pub fn matches(&self, cells: &[String]) -> bool {
        let cell = |c: usize| cells.get(c).map_or("", String::as_str);
        self.hidden
            .iter()
            .all(|(c, h)| cells.get(*c).is_none_or(|v| !h.contains(v)))
            && self
                .text
                .iter()
                .all(|(c, f)| f.is_empty() || text_matches(f, cell(*c)))
            && self
                .ranges
                .iter()
                .all(|(c, f)| f.is_empty() || range_matches(f, *c, cell(*c)))
    }
}

/// W-7 (`skin-library.md` v0.3 §3c): Art des Filters einer Spalte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    /// kein Filterknopf (#, Dateiname, Dauer)
    None,
    /// Textfilter mit Vervollständigung (Titel, Album, Interpret)
    Text,
    /// Bereich von – bis: Jahr
    Year,
    /// Bereich von – bis: Datum (Zuletzt gespielt)
    Date,
    /// Auswahlliste (Genre, Labels/Format, Bewertungen)
    Choice,
}

/// W-7: Filterart der Spalte `c` (Reihenfolge wie [`jam_skin_engine::ML_COLUMNS`]).
pub fn filter_kind(c: usize) -> FilterKind {
    match c {
        2..=4 => FilterKind::Text,
        6 => FilterKind::Year,
        11 => FilterKind::Date,
        5 | 7 | 9 | 10 => FilterKind::Choice,
        _ => FilterKind::None,
    }
}

/// BUG-119: Treffer der Schnellsuche des Baums (`needle` klein, leer = alle) je Eintrag: ein
/// Eintrag bleibt, wenn seine Beschriftung den Text enthält, wenn ein Eintrag darunter ihn
/// enthält (oberer Eintrag) oder wenn sein oberer Eintrag ihn enthält.
fn tree_search_hits(nodes: &[(TreeNode, NodeFilter)], needle: &str) -> Vec<bool> {
    if needle.is_empty() {
        return vec![true; nodes.len()];
    }
    let own: Vec<bool> = nodes
        .iter()
        .map(|(n, _)| n.label.to_lowercase().contains(needle))
        .collect();
    let mut out = own.clone();
    // je oberem Eintrag (Tiefe 0) samt Unterknoten
    let mut k = 0;
    while k < nodes.len() {
        let mut end = k + 1;
        while end < nodes.len() && nodes[end].0.depth > nodes[k].0.depth {
            end += 1;
        }
        if own[k] {
            out[k..end].iter_mut().for_each(|v| *v = true);
        } else if own[k + 1..end].iter().any(|&v| v) {
            out[k] = true;
        }
        k = end;
    }
    out
}

/// W-7: Textfilter: gleicher Wert (ohne Groß-/Kleinschreibung), enthält einen Eintrag oder
/// leer bei „(leer)“.
pub fn text_matches(f: &LibraryTextFilter, cell: &str) -> bool {
    let v = cell.trim();
    if v.is_empty() {
        return f.empty;
    }
    let low = v.to_lowercase();
    f.values.iter().any(|x| x.trim().to_lowercase() == low)
        || f.contains.iter().any(|x| low.contains(&x.to_lowercase()))
}

/// W-7: Zahl einer Zelle für den Bereichsfilter: Jahr bzw. Datum `JJJJMMTT` (Zelle
/// `JJJJ-MM-TT hh:mm`).
pub fn range_value(c: usize, cell: &str) -> Option<i64> {
    let v = cell.trim();
    if filter_kind(c) == FilterKind::Date {
        crate::filterwin::parse_date(v.get(..10)?)
    } else {
        v.parse().ok()
    }
}

/// W-7: Bereichsfilter (Grenzen eingeschlossen, fehlende offen; leere Zellen nur mit
/// „(leer)“).
pub fn range_matches(f: &LibraryRangeFilter, c: usize, cell: &str) -> bool {
    match range_value(c, cell) {
        None => f.empty,
        Some(_) if f.from.is_none() && f.to.is_none() => false,
        Some(v) => f.from.is_none_or(|a| v >= a) && f.to.is_none_or(|b| v <= b),
    }
}

/// N6: Zeile vor Filter und Sortierung.
struct RowEntry {
    cells: Vec<String>,
    keys: Vec<String>,
    path: PathBuf,
    /// Nummer des Lesezeichens (Reiter „Lesezeichen“)
    bookmark: Option<usize>,
    ms: u64,
    size: u64,
}

/// N6: Sortierschlüssel je Spalte: Zahlen mit führenden Nullen (Nr., Jahr, Dauer, Bewertung,
/// letzte Wiedergabe), Texte klein geschrieben.
fn sort_keys(t: Option<&Track>, cells: &[String]) -> Vec<String> {
    let num = |v: Option<u64>| v.map(|n| format!("{n:020}")).unwrap_or_default();
    cells
        .iter()
        .enumerate()
        .map(|(c, cell)| match (c, t) {
            (0, Some(t)) => num(t.tags.track.map(u64::from)),
            (6, _) => num(cell.trim().parse().ok()),
            (8, Some(t)) => num(t.duration_ms),
            (9 | 10, Some(t)) => num(Some(u64::from(t.stats.rating))),
            (11, Some(t)) => num(t.stats.last_played.map(|v| v.max(0) as u64)),
            _ => cell.to_lowercase(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BuildKey {
    generation: u64,
    grouping: usize,
    source: usize,
    node: Option<NodeFilter>,
    letter: Option<String>,
    folders: Vec<PathBuf>,
    search: String,
    tree_search: String,
    bookmarks: Vec<BookmarkRow>,
    columns: ColumnState,
}

impl Default for MlState {
    fn default() -> Self {
        MlState {
            grouping: 0,
            source: 0,
            node: None,
            node_filter: None,
            nodes: Vec::new(),
            letter: None,
            paths: Vec::new(),
            search: TextEdit::new("", false),
            tree_search: TextEdit::new("", false),
            view: LibraryView::default(),
            anchor: None,
            built: None,
            split: None,
            size: None,
            press: None,
            menu_request: None,
            ask: None,
            ask_bookmarks: None,
            mouse: (0, 0),
            bookmark_rows: Vec::new(),
            unhandled: false,
            columns: BTreeMap::new(),
            widths: BTreeMap::new(),
            unfiltered: Arc::new(Vec::new()),
            filter_menu: None,
            menu_checked: Vec::new(),
            filter_pane: None,
        }
    }
}

/// Text einer Gruppe; leer → „(unbekannt)“.
fn label_or_unknown(s: &str) -> String {
    if s.trim().is_empty() {
        tr("ml.unknown").to_owned()
    } else {
        s.to_owned()
    }
}

/// Dauer als `m:ss` bzw. `h:mm:ss`.
pub fn duration_text(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Unix-Sekunden als `JJJJ-MM-TT hh:mm` in Ortszeit (Antwort 549; gespeichert bleibt UTC).
pub fn date_text(t: i64) -> String {
    date_text_at(t, local_offset(t))
}

/// Abstand der Ortszeit zu UTC in Sekunden zum Zeitpunkt `t` (Sommerzeit je Zeitpunkt).
pub fn local_offset(t: i64) -> i64 {
    use chrono::Offset;
    chrono::DateTime::from_timestamp(t, 0).map_or(0, |d| {
        i64::from(
            d.with_timezone(&chrono::Local)
                .offset()
                .fix()
                .local_minus_utc(),
        )
    })
}

/// Unix-Sekunden als `JJJJ-MM-TT hh:mm` mit dem Abstand `offset` (Sekunden) zu UTC.
pub fn date_text_at(t: i64, offset: i64) -> String {
    let t = t + offset;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    // Tage seit 1970 → Datum (Algorithmus nach H. Hinnant, „civil_from_days“)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}",
        secs / 3600,
        secs / 60 % 60
    )
}

/// Bewertung als Sterne (leer bei 0).
pub fn stars_text(r: u8) -> String {
    if r == 0 {
        return String::new();
    }
    let r = usize::from(r.min(5));
    format!("{}{}", "★".repeat(r), "☆".repeat(5 - r))
}

/// Treffer der Schnellsuche nach der Regel der Playlist (`skin-list-controls.md` §3.8).
pub fn search_hit(t: &Track, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let file = t
        .path
        .file_name()
        .map(|f| f.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    [
        t.display_title().to_lowercase(),
        t.tags.artist.to_lowercase(),
        t.tags.album.to_lowercase(),
        file,
    ]
    .iter()
    .any(|s| s.contains(needle))
}

/// Zellen einer Tabellenzeile in der Spaltenfolge von [`ML_COLUMNS`] (§3.2).
pub fn row_cells(t: &Track) -> Vec<String> {
    let file = t
        .path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stars = stars_text(t.stats.rating);
    let cells = vec![
        t.tags.track.map(|n| n.to_string()).unwrap_or_default(),
        file,
        t.display_title(),
        t.tags.album.to_string(),
        t.tags.artist.to_string(),
        t.tags.genre.to_string(),
        jam_library::model::year_of(&t.tags.year),
        String::new(),
        t.duration_ms.map(duration_text).unwrap_or_default(),
        stars.clone(),
        stars,
        t.stats.last_played.map(date_text).unwrap_or_default(),
    ];
    debug_assert_eq!(cells.len(), ML_COLUMNS.len());
    cells
}

/// Baumknoten einer Gruppierung: Beschriftung, Tiefe und Filter. Zwei Ebenen: jede obere
/// Gruppe gefolgt von ihren Untergruppen.
pub fn tree_nodes(lib: &Library, levels: &[GroupBy]) -> Vec<(TreeNode, Vec<(GroupBy, String)>)> {
    let mut out = Vec::new();
    let Some(&top) = levels.first() else {
        return out;
    };
    for g in lib.groups(top, &Filter::default()) {
        let within = vec![(top, g.key.clone())];
        out.push((
            TreeNode {
                label: label_or_unknown(&g.label),
                depth: 0,
            },
            within.clone(),
        ));
        if let Some(&sub) = levels.get(1) {
            let f = Filter {
                within: within.clone(),
                ..Filter::default()
            };
            for s in lib.groups(sub, &f) {
                let mut w = within.clone();
                w.push((sub, s.key.clone()));
                out.push((
                    TreeNode {
                        label: label_or_unknown(&s.label),
                        depth: 1,
                    },
                    w,
                ));
            }
        }
    }
    out
}

impl MlState {
    /// Neu aufbauen, falls sich Bibliothek oder Auswahl geändert haben; `true` bei Änderung.
    /// `bookmarks`: Lesezeichen der Sitzung; `folders`: Musikordner.
    pub fn rebuild(
        &mut self,
        lib: Option<&Library>,
        bookmarks: &[BookmarkRow],
        folders: &[PathBuf],
    ) -> bool {
        let key = BuildKey {
            generation: lib.map_or(0, Library::generation),
            grouping: self.grouping,
            source: self.source,
            node: self.node_filter.clone(),
            letter: self.letter.clone(),
            folders: folders.to_vec(),
            search: self.search.text.to_lowercase(),
            tree_search: self.tree_search.text.to_lowercase(),
            bookmarks: bookmarks.to_vec(),
            columns: self.column_state(),
        };
        if let Some((k, at)) = &self.built {
            if *k == key {
                return false;
            }

            // während des Einlesens nicht bei jeder Änderung
            let only_data = BuildKey {
                generation: k.generation,
                ..key.clone()
            } == *k;
            if only_data && at.elapsed() < REBUILD_EVERY {
                return false;
            }
        }
        let needle = key.search.clone();
        let old_sel: Vec<PathBuf> = self
            .view
            .selected
            .iter()
            .enumerate()
            .filter(|(_, &s)| s)
            .filter_map(|(k, _)| self.paths.get(k).cloned())
            .collect();
        let old_focus = self.view.focus.and_then(|k| self.paths.get(k).cloned());
        let mut v = LibraryView {
            sources: SOURCES.iter().map(|k| tr(k).to_owned()).collect(),
            source: self.source,
            grouping: tr(GROUPINGS[self.grouping].0).to_owned(),
            group_mode: self.grouping as i64,
            hscroll: self.view.hscroll,
            ..LibraryView::default()
        };
        let mut entries: Vec<RowEntry> = Vec::new();
        self.nodes.clear();
        if self.source == 0 {
            if let Some(lib) = lib {
                let levels = GROUPINGS[self.grouping].1;
                // linke Liste: Gruppen bzw. (keine Gruppierung, X6) „(alle anzeigen)“ und die
                // Musikordner – nur mit Inhalt (die leere Bibliothek bleibt wie bisher)
                let mut all: Vec<(TreeNode, NodeFilter)> = Vec::new();
                let mut fixed = 0;
                if levels.is_empty() {
                    if !lib.is_empty() {
                        all.push((
                            TreeNode {
                                label: tr("ml.show_all").to_owned(),
                                depth: 0,
                            },
                            NodeFilter::default(),
                        ));
                        fixed = 1;
                        for f in folders {
                            all.push((
                                TreeNode {
                                    label: f.to_string_lossy().replace('\\', "/"),
                                    depth: 0,
                                },
                                NodeFilter {
                                    under: Some(f.clone()),
                                    ..NodeFilter::default()
                                },
                            ));
                        }
                    }
                } else {
                    for (n, f) in tree_nodes(lib, levels) {
                        all.push((
                            n,
                            NodeFilter {
                                within: f,
                                ..NodeFilter::default()
                            },
                        ));
                    }
                }
                // Buchstabenindex: Anfangsbuchstaben der oberen Ebene (ohne „(alle anzeigen)“);
                // ohne Gruppierung die der Interpreten aller Titel (F6b, BUG-041, Rückfrage 417 –
                // vorher die der Ordnerpfade, also meist nur ein Buchstabe)
                let by_artist = levels.is_empty();
                let mut letters: Vec<String> = if by_artist {
                    lib.query(&Filter::default(), &[])
                        .into_iter()
                        .filter_map(artist_letter)
                        .collect()
                } else {
                    all[fixed..]
                        .iter()
                        .filter(|(n, _)| n.depth == 0)
                        .filter_map(|(n, _)| index_letter(&n.label))
                        .collect()
                };
                letters.sort();
                letters.dedup();
                if self.letter.as_ref().is_some_and(|l| !letters.contains(l)) {
                    self.letter = None;
                }
                v.index_selected = self
                    .letter
                    .as_ref()
                    .and_then(|l| letters.iter().position(|x| x == l));
                v.index = letters;
                // BUG-119: Schnellsuche des Baums – Einträge, deren Beschriftung den Text
                // enthält, mit ihrem oberen Eintrag bzw. ihren Unterknoten; „(alle anzeigen)“
                // bleibt
                let tree_hits = tree_search_hits(&all[fixed..], &key.tree_search);
                // Buchstabe gewählt: nur Einträge mit diesem Anfangsbuchstaben (Unterknoten
                // gehören zu ihrem oberen Eintrag)
                let mut keep = true;
                for (k, (n, f)) in all.into_iter().enumerate() {
                    if k >= fixed && n.depth == 0 && !by_artist {
                        keep = self
                            .letter
                            .as_ref()
                            .is_none_or(|l| index_letter(&n.label).as_ref() == Some(l));
                    }
                    if k < fixed || (keep && tree_hits[k - fixed]) {
                        v.tree.push(n);
                        self.nodes.push(f);
                    }
                }
                // keine Gruppierung: ohne Wahl gilt „(alle anzeigen)“
                if fixed == 1 && self.node_filter.is_none() {
                    self.node_filter = Some(NodeFilter::default());
                }
                // gewählter Knoten nach seinem Filter
                self.node = self
                    .node_filter
                    .as_ref()
                    .and_then(|f| self.nodes.iter().position(|n| n == f));
                if self.node.is_none() {
                    self.node_filter = None;
                }
                let nf = self.node_filter.clone().unwrap_or_default();
                let filter = Filter {
                    within: nf.within,
                    under: nf.under,
                    ..Filter::default()
                };
                // Vorgabesortierung: Dateipfad (§3.10)
                let sort = [Sort::asc(SortKey::Path)];
                let letter = self.letter.clone().filter(|_| by_artist);
                for t in lib.query(&filter, &sort) {
                    if !search_hit(t, &needle) {
                        continue;
                    }
                    // ohne Gruppierung beschränkt der Buchstabe die Tabelle (Interpret)
                    if letter.is_some() && artist_letter(t) != letter {
                        continue;
                    }
                    let cells = row_cells(t);
                    entries.push(RowEntry {
                        keys: sort_keys(Some(t), &cells),
                        cells,
                        path: t.path.clone(),
                        bookmark: None,
                        ms: t.duration_ms.unwrap_or(0),
                        size: t.size,
                    });
                }
            }
        } else {
            // Lesezeichen: Name als Titel, übrige Spalten aus der Bibliothek, falls bekannt;
            // Adressen (Radio, Podcast-Folgen) mit der Adresse als Dateiname (BUG-100/101),
            // die Art in der Spalte „Labels“ (W-3)
            for b in bookmarks {
                let p = &b.path;
                let track = lib.and_then(|l| l.get(p));
                let mut cells = track.map(row_cells).unwrap_or_else(|| {
                    let mut c = vec![String::new(); ML_COLUMNS.len()];
                    c[1] = if jam_audio::is_stream_url(p) {
                        p.to_string_lossy().into_owned()
                    } else {
                        p.file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    };
                    c
                });
                cells[2] = b.name.clone();
                cells[7] = b.kind.clone();
                let hay = format!("{}\n{}", b.name, cells[1]).to_lowercase();
                if !needle.is_empty()
                    && !hay.contains(&needle)
                    && !track.is_some_and(|t| search_hit(t, &needle))
                {
                    continue;
                }
                entries.push(RowEntry {
                    keys: sort_keys(track, &cells),
                    cells,
                    path: p.clone(),
                    bookmark: Some(b.index),
                    ms: track.and_then(|t| t.duration_ms).unwrap_or(0),
                    size: track.map_or(0, |t| t.size),
                });
            }
            self.node = None;
        }
        // N6 (§3a): Werte vor den Spaltenfiltern; dann filtern und sortieren (stabil, bei
        // gleichem Schlüssel bleibt die Vorgabe-Reihenfolge)
        self.unfiltered = Arc::new(entries.iter().map(|e| e.cells.clone()).collect());
        let cs = key.columns.clone();
        entries.retain(|e| cs.matches(&e.cells));
        if let Some((c, desc)) = cs.sort {
            entries.sort_by(|a, b| {
                let o = a.keys.get(c).cmp(&b.keys.get(c));
                if desc {
                    o.reverse()
                } else {
                    o
                }
            });
        }
        v.sort = cs.sort;
        v.widths = self.view_widths();
        v.filtered = cs.filtered_columns();
        let mut rows = Vec::with_capacity(entries.len());
        let mut paths = Vec::with_capacity(entries.len());
        let mut marks = Vec::new();
        for e in entries {
            v.total_ms += e.ms;
            v.total_size += e.size;
            rows.push(e.cells);
            paths.push(e.path);
            marks.extend(e.bookmark);
        }
        self.bookmark_rows = marks;
        v.rows = Arc::new(rows);
        v.tree_selected = self.node;
        v.selected = paths.iter().map(|p| old_sel.contains(p)).collect();
        v.focus = old_focus.and_then(|f| paths.iter().position(|p| *p == f));
        v.scroll = self.view.scroll.min(paths.len().saturating_sub(1));
        v.tree_scroll = self.view.tree_scroll.min(v.tree.len().saturating_sub(1));
        self.paths = paths;
        self.view = v;
        // mit dem Knoten und Buchstaben nach dem Aufbau (die er selbst setzen kann), sonst
        // baut der nächste Abgleich noch einmal auf (F6b, BUG-042)
        let key = BuildKey {
            node: self.node_filter.clone(),
            letter: self.letter.clone(),
            ..key
        };
        self.built = Some((key, Instant::now()));
        true
    }

    /// BUG-090: Breite der Spalte `c` der aktuellen Ansicht setzen (mindestens
    /// [`jam_skin_engine::ML_COLUMN_MIN_WIDTH`]); ohne Neuaufbau der Zeilen. `true` bei Änderung.
    pub fn set_column_width(&mut self, c: usize, w: i32) -> bool {
        if c >= ML_COLUMNS.len() {
            return false;
        }
        let w = w.max(jam_skin_engine::ML_COLUMN_MIN_WIDTH);
        if jam_skin_engine::column_width(Some(&self.view), c) == w {
            return false;
        }
        self.widths
            .entry((self.source, self.grouping))
            .or_default()
            .insert(c, w);
        self.view.widths = self.view_widths();
        true
    }

    /// BUG-090: Breiten der aktuellen Ansicht für [`LibraryView::widths`] (0 = Vorgabe).
    fn view_widths(&self) -> Vec<i32> {
        match self.widths.get(&(self.source, self.grouping)) {
            Some(m) if !m.is_empty() => (0..ML_COLUMNS.len())
                .map(|c| m.get(&c).copied().unwrap_or(0))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// N6: Sortierung und Filter der aktuellen Ansicht.
    pub fn column_state(&self) -> ColumnState {
        self.columns
            .get(&(self.source, self.grouping))
            .cloned()
            .unwrap_or_default()
    }

    fn column_state_mut(&mut self) -> &mut ColumnState {
        self.columns
            .entry((self.source, self.grouping))
            .or_default()
    }

    /// N6 (§3a Nr. 1): Klick auf den Kopf von Spalte `c`: aufsteigend → absteigend →
    /// unsortiert; eine andere Spalte beginnt mit aufsteigend.
    pub fn cycle_sort(&mut self, c: usize) {
        let st = self.column_state_mut();
        st.sort = match st.sort {
            Some((k, false)) if k == c => Some((c, true)),
            Some((k, true)) if k == c => None,
            _ => Some((c, false)),
        };
        self.view.scroll = 0;
    }

    /// N6 (§3a Nr. 2): unterschiedliche Werte der Spalte `c` (alphabetisch, ohne Rücksicht auf
    /// Groß-/Kleinschreibung) und ob sie sichtbar sind.
    pub fn filter_values(&self, c: usize) -> Vec<(String, bool)> {
        let hidden = self.column_state().hidden.remove(&c).unwrap_or_default();
        let mut vals: Vec<String> = self
            .unfiltered
            .iter()
            .filter_map(|r| r.get(c).cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        vals.sort_by_key(|v| v.to_lowercase());
        vals.into_iter()
            .map(|v| {
                let on = !hidden.contains(&v);
                (v, on)
            })
            .collect()
    }

    /// N6 (§3a Nr. 3/5): Filter der Spalte `c` übernehmen: sichtbar sind die Werte `shown`.
    pub fn set_filter(&mut self, c: usize, values: &[String], shown: &BTreeSet<String>) {
        let hidden: BTreeSet<String> = values
            .iter()
            .filter(|v| !shown.contains(*v))
            .cloned()
            .collect();
        let st = self.column_state_mut();
        if hidden.is_empty() {
            st.hidden.remove(&c);
        } else {
            st.hidden.insert(c, hidden);
        }
        self.view.scroll = 0;
    }

    /// W-7: Textfilter der Spalte `c` übernehmen (leer = „alle“).
    pub fn set_text_filter(&mut self, c: usize, f: LibraryTextFilter) {
        let st = self.column_state_mut();
        if f.is_empty() {
            st.text.remove(&c);
        } else {
            st.text.insert(c, f);
        }
        self.view.scroll = 0;
    }

    /// W-7: Bereichsfilter der Spalte `c` übernehmen (leer = „alle“).
    pub fn set_range_filter(&mut self, c: usize, f: LibraryRangeFilter) {
        let st = self.column_state_mut();
        if f.is_empty() {
            st.ranges.remove(&c);
        } else {
            st.ranges.insert(c, f);
        }
        self.view.scroll = 0;
    }

    /// Neuaufbau erzwingen (beim nächsten Abgleich).
    pub fn invalidate(&mut self) {
        self.built = None;
    }

    /// Gewählte Dateien (in Tabellenreihenfolge); ohne Auswahl die fokussierte.
    /// BUG-102: Reiter „Lesezeichen“: Nummern der ausgewählten (sonst des fokussierten)
    /// Lesezeichen; im Reiter „Lokale Dateien“ leer.
    pub fn selected_bookmarks(&self) -> Vec<usize> {
        if self.source == 0 {
            return Vec::new();
        }
        let v: Vec<usize> = (0..self.bookmark_rows.len())
            .filter(|&k| self.view.is_selected(k))
            .map(|k| self.bookmark_rows[k])
            .collect();
        if v.is_empty() {
            self.view
                .focus
                .and_then(|k| self.bookmark_rows.get(k).copied())
                .into_iter()
                .collect()
        } else {
            v
        }
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        let v: Vec<PathBuf> = (0..self.paths.len())
            .filter(|&k| self.view.is_selected(k))
            .map(|k| self.paths[k].clone())
            .collect();
        if v.is_empty() {
            self.view
                .focus
                .and_then(|k| self.paths.get(k).cloned())
                .into_iter()
                .collect()
        } else {
            v
        }
    }

    /// Nur Zeile `k` wählen und fokussieren.
    fn select_only(&mut self, k: usize) {
        self.view.selected = vec![false; self.paths.len()];
        if let Some(s) = self.view.selected.get_mut(k) {
            *s = true;
        }
        self.view.focus = Some(k);
        self.anchor = Some(k);
    }

    /// Klick auf Zeile `k` mit Strg/Umschalt (wie die Playlist, §3.7).
    fn click_row(&mut self, k: usize, m: KeyModifiers) {
        if self.view.selected.len() != self.paths.len() {
            self.view.selected = vec![false; self.paths.len()];
        }
        if m.shift {
            let a = self.anchor.unwrap_or(k);
            let (lo, hi) = (a.min(k), a.max(k));
            if !m.ctrl {
                self.view.selected.iter_mut().for_each(|s| *s = false);
            }
            for s in &mut self.view.selected[lo..=hi] {
                *s = true;
            }
            self.view.focus = Some(k);
        } else if m.ctrl {
            self.view.selected[k] = !self.view.selected[k];
            self.view.focus = Some(k);
            self.anchor = Some(k);
        } else {
            self.select_only(k);
        }
    }

    /// Knoten wählen (`None` = „*“); `true` bei Änderung.
    pub fn select_node(&mut self, node: Option<usize>) -> bool {
        let f = node.and_then(|k| self.nodes.get(k).cloned());
        let node = f.as_ref().and(node);
        if node == self.node && f == self.node_filter {
            return false;
        }
        self.node = node;
        self.node_filter = f;
        self.view.tree_selected = node;
        self.view.scroll = 0;
        self.view.selected.clear();
        self.view.focus = None;
        self.anchor = None;
        true
    }

    /// Buchstaben des Index wählen (`None` = „*“, X6); `true` bei Änderung.
    pub fn select_letter(&mut self, k: Option<usize>) -> bool {
        let l = k.and_then(|k| self.view.index.get(k).cloned());
        if l == self.letter {
            return false;
        }
        self.letter = l;
        self.view.index_selected = k.filter(|_| self.letter.is_some());
        self.view.tree_scroll = 0;
        true
    }

    /// Gruppierung wählen; der Knoten geht auf „*“.
    pub fn set_grouping(&mut self, g: usize) -> bool {
        if g >= GROUPINGS.len() || g == self.grouping {
            return false;
        }
        self.grouping = g;
        self.node = None;
        self.node_filter = None;
        self.letter = None;
        self.view.tree_scroll = 0;
        self.view.scroll = 0;
        true
    }
}

impl FormWindow {
    /// Hat der Skin ein Bibliotheksfenster?
    pub fn has_library_window(&self) -> bool {
        self.forms.library.is_some()
    }

    /// Ist das Bibliotheksfenster offen?
    pub fn library_open(&self) -> bool {
        self.forms.library.as_ref().is_some_and(|p| p.open)
    }

    /// Bibliotheksfenster öffnen/schließen; `true` bei Änderung.
    pub fn set_library_open(&mut self, open: bool) -> bool {
        let Some(p) = self.forms.library.as_mut() else {
            return false;
        };
        if p.open == open {
            return false;
        }
        p.open = open;
        p.generation += 1;
        if open {
            self.forms.ml.invalidate();
        }
        self.update();
        true
    }

    /// Zustand der Bibliothek (Tests).
    #[cfg(test)]
    pub fn ml(&self) -> &MlState {
        &self.forms.ml
    }

    /// Formular des Bibliotheksfensters (Tests).
    #[cfg(test)]
    pub fn ml_form(&self) -> Option<&jam_skin_engine::Form> {
        self.forms.library.as_ref().map(|p| &p.form)
    }

    /// N0 (BUG-082, Antwort 531): Bibliothek im Hauptformular eingebettet und sichtbar (M5),
    /// ohne offenes eigenes Fenster?
    pub fn ml_embedded(&self) -> bool {
        !self.library_open() && self.form.docked_shown(&self.ml_docked_name()) == Some(true)
    }

    /// N7 (BUG-082): Name des eingebetteten Bibliotheksformulars – erkannt an `MLTable` bzw.
    /// `MLGroupingTree` (M5: `ml`); ohne solches [`ML_FORM`].
    pub fn ml_docked_name(&self) -> String {
        self.form
            .docked_library_form()
            .unwrap_or(ML_FORM)
            .to_owned()
    }

    /// Bibliothek sichtbar (eigenes Fenster, eingebettet oder per Skript abgedockt).
    pub fn ml_visible(&self) -> bool {
        self.library_open() || self.ml_embedded() || self.ml_undocked_name().is_some()
    }

    /// BUG-137 Nachtrag (b): per Skript abgedocktes Bibliotheksformular mit offenem eigenem
    /// Fenster (Charm Classic: `MusicLibraryWindow`), erkannt an `MLTable`/`MLGroupingTree`.
    pub(super) fn ml_undocked_name(&self) -> Option<String> {
        if self.library_open() || self.ml_embedded() {
            return None;
        }
        self.undock_wins
            .iter()
            .filter(|u| u.open)
            .find(|u| {
                self.form
                    .undocked_form(&u.name)
                    .is_some_and(|f| f.has_library_lists())
            })
            .map(|u| u.name.clone())
    }

    /// Fenster, das die Bibliothek zeigt: `None` = Hauptfenster (eingebettet), sonst das
    /// Fenster der per Skript abgedockten Bibliothek bzw. das Bibliotheksfenster.
    pub(super) fn ml_window_key(&self) -> Option<u64> {
        if self.ml_embedded() {
            return None;
        }
        if let Some(k) = self.ml_undocked_name().and_then(|n| self.undock_index(&n)) {
            return Some(super::undockwin::UNDOCK_KEY0 + k as u64);
        }
        Some(ML_KEY)
    }

    /// Formular, das die Bibliothek zeigt: das des Bibliotheksfensters bzw. (eingebettet) das
    /// in das Hauptformular eingebettete; beide in Koordinaten ihres Fensters.
    pub(super) fn ml_host(&self) -> Option<&jam_skin_engine::Form> {
        if self.ml_embedded() {
            self.form.docked_form_named(&self.ml_docked_name())
        } else if let Some(n) = self.ml_undocked_name() {
            // BUG-137 Nachtrag (b): per Skript abgedockt, im eigenen Fenster
            self.form.undocked_form(&n)
        } else {
            self.forms.library.as_ref().map(|p| &p.form)
        }
    }

    /// Wie [`FormWindow::ml_host`], veränderbar.
    pub(super) fn ml_host_mut(&mut self) -> Option<&mut jam_skin_engine::Form> {
        if self.ml_embedded() {
            let name = self.ml_docked_name();
            self.form.docked_form_named_mut(&name)
        } else if let Some(n) = self.ml_undocked_name() {
            self.form.undocked_form_mut(&n)
        } else {
            self.forms.library.as_mut().map(|p| &mut p.form)
        }
    }

    /// Bildschirmlage des Fensters, das die Bibliothek zeigt.
    pub(super) fn ml_origin(&self) -> Option<(i32, i32)> {
        if self.ml_embedded() {
            self.main_pos
        } else if let Some(n) = self.ml_undocked_name() {
            self.undock_index(&n).and_then(|k| self.undock_wins[k].pos)
        } else {
            self.forms.library.as_ref().and_then(|p| p.pos)
        }
    }

    /// BUG-113: Lage eines Aufklappfelds am Kopf der Spalte `c` (Druck bei (`x`, `y`)): linke
    /// Kante des Spaltenkopfs, Unterkante der Kopfzeile.
    fn ml_header_anchor(&self, c: usize, x: i32, y: i32) -> (i32, i32) {
        let Some(f) = self.ml_host() else {
            return (x, y);
        };
        let ours = |xx: i32| {
            matches!(
                f.library_hit(xx, y),
                Some(LibraryHit::Header(k) | LibraryHit::HeaderFilter(k)) if k == c
            )
        };
        let mut left = x;
        while left > 0 && ours(left - 1) {
            left -= 1;
        }
        (left, f.library_header_bottom().unwrap_or(y))
    }

    /// Testzugang (`JAMPLAYER_TEST_COMMAND=ml.filter:<Spalte>` bzw. `ml.filter:any`, BUG-113):
    /// Aufklappfeld des Text- bzw. Bereichsfilters der Spalte `c` (`None`: der erste sichtbare)
    /// wie nach Klick auf ihren Filterknopf öffnen. Liefert die Spalte; `None`, wenn kein
    /// solcher Filterknopf zu sehen ist.
    pub(super) fn ml_test_filter(&mut self, c: Option<usize>) -> Option<usize> {
        let f = self.ml_host()?;
        let r = f.library_rect(true)?;
        let (x, y, k) = (r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
            .find_map(|(x, y)| match f.library_hit(x, y) {
                Some(LibraryHit::HeaderFilter(k))
                    if c.map_or(filter_kind(k) != FilterKind::Choice, |c| c == k) =>
                {
                    Some((x, y, k))
                }
                _ => None,
            })?;
        let at = self.ml_header_anchor(k, x, y);
        self.ml_filter_open_at(k, at);
        Some(k)
    }

    /// N0: Soll das Mausereignis des Hauptfensters zuerst an die eingebettete Bibliothek?
    pub(super) fn ml_wants(&self, event: PointerEvent) -> bool {
        if !self.ml_embedded() {
            return false;
        }
        let inside = |x: i32, y: i32| {
            self.form
                .docked_form_rect(&self.ml_docked_name())
                .is_some_and(|r| r.contains(x, y))
        };
        match event {
            PointerEvent::Pressed(x, y, _)
            | PointerEvent::DoubleClicked(x, y)
            | PointerEvent::Wheel(x, y, _) => inside(x, y),
            PointerEvent::Moved(..) => true,
            PointerEvent::Released(..) | PointerEvent::Cancel => self.forms.ml.press.is_some(),
            _ => false,
        }
    }

    /// Inhalt für den Wiedergabezustand (nur bei sichtbarer Bibliothek aufgebaut).
    pub(super) fn ml_view(&mut self) -> Option<LibraryView> {
        if !self.ml_visible() {
            return None;
        }
        let bookmarks: Vec<BookmarkRow> = self
            .live
            .as_ref()
            .map(|l| {
                l.session
                    .bookmarks
                    .all()
                    .iter()
                    .enumerate()
                    .map(|(index, b)| BookmarkRow {
                        index,
                        path: match &b.location {
                            jam_playlist::Location::File(p) => p.clone(),
                            jam_playlist::Location::Url(u) => PathBuf::from(u),
                        },
                        name: b.name.clone(),
                        kind: super::bmctl::kind_label(b.kind).to_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let folders = self
            .library
            .as_ref()
            .map(|l| l.folders())
            .unwrap_or_default();
        let ml = &mut self.forms.ml;
        let changed = match self.library.as_ref() {
            Some(l) => l.read(|lib| ml.rebuild(Some(lib), &bookmarks, &folders)),
            None => ml.rebuild(None, &bookmarks, &folders),
        };
        if changed {
            if let Some(p) = self.forms.library.as_mut() {
                p.generation += 1;
            }
        }
        Some(self.forms.ml.view.clone())
    }

    /// Fensterangaben des offenen Bibliotheksfensters.
    pub(super) fn ml_spec(&self, screen: (i32, i32, u32, u32)) -> Option<ExtraSpec> {
        let p = self.forms.library.as_ref().filter(|p| p.open)?;
        let size = self.forms.ml.size.unwrap_or_else(|| p.size());
        let pos = p
            .pos
            .unwrap_or_else(|| super::formwins::centered(screen, size));
        Some(ExtraSpec {
            key: ML_KEY,
            title: format!("{} – {}", tr("title.library"), self.title),
            size,
            pos: Some(pos),
            generation: p.generation,
            min_size: p.form.min_size(),
            max_size: p.form.max_size(),
            ..ExtraSpec::default()
        })
    }

    /// Bild des Bibliotheksfensters (merkt die Größe).
    pub(super) fn ml_render(&mut self, size: (u32, u32)) -> Option<jam_render::Surface> {
        // BUG-113: Größenänderung des Bibliotheksfensters schließt das Aufklappfeld
        if self.forms.ml.size.is_some_and(|s| s != size)
            && self.filter_parent() == Some(Some(ML_KEY))
        {
            self.filter_close();
        }
        self.forms.ml.size = Some(size);
        let split = self.forms.ml.split;
        let p = self.forms.library.as_mut()?;
        p.form.layout(size);
        // gespeicherter Teiler (Sitzung, Skinwechsel)
        if let (Some(s), Some(n)) = (split, p.form.first_splitter()) {
            if p.form.split_size(n).is_some_and(|(now, _)| now != s) {
                p.form.set_split_size(n, s);
            }
        }
        let mut s = jam_render::Surface::for_ui(size.0, size.1)?;
        p.form.render(&mut s);
        Some(s)
    }

    fn ml_pane(&mut self) -> Option<&mut SkinPane> {
        self.forms.library.as_mut()
    }

    /// W-7: nach einem übernommenen Filter neu aufbauen und zeichnen.
    pub(super) fn ml_filter_applied(&mut self) {
        self.ml_redraw();
    }

    fn ml_redraw(&mut self) -> bool {
        self.update();
        if let Some(p) = self.forms.library.as_mut() {
            p.generation += 1;
        }
        self.undock_touch();
        true
    }

    /// Registerkarte der Datenquellen unter (`x`, `y`).
    fn ml_tab_at(&self, x: i32, y: i32) -> Option<usize> {
        let f = self.ml_host()?;
        (0..f.nodes().len()).find_map(|i| {
            f.tabs(i)
                .into_iter()
                .find(|t| t.clip.contains(x, y))
                .map(|t| t.index)
        })
    }

    /// N0: Mausereignis des Hauptfensters an die eingebettete Bibliothek; `None`, wenn es
    /// keines der Bibliothek ist (das Hauptformular bekommt es dann wie sonst).
    pub(super) fn ml_embedded_pointer(&mut self, event: PointerEvent) -> Option<Reaction> {
        if !self.ml_wants(event) {
            return None;
        }
        self.forms.ml.unhandled = false;
        let r = self.ml_pointer(event);
        (!std::mem::take(&mut self.forms.ml.unhandled)).then_some(r)
    }

    /// N0: nach dem Hauptformular – Bildlauf durch eine `ScrollBar` der eingebetteten
    /// Bibliothek übernehmen; `true` = neu zeichnen.
    pub(super) fn ml_embedded_scroll(&mut self) -> bool {
        if !self.ml_embedded() {
            return false;
        }
        let Some((table, row)) = self.ml_host_mut().and_then(|f| f.take_library_scroll()) else {
            return false;
        };
        let v = &mut self.forms.ml.view;
        if table {
            v.scroll = row.min(v.rows.len().saturating_sub(1));
        } else {
            v.tree_scroll = row.min(v.tree.len().saturating_sub(1));
        }
        self.ml_redraw()
    }

    /// Mausereignis im Bibliotheksfenster (bzw. N0: in der eingebetteten Bibliothek).
    pub(super) fn ml_pointer(&mut self, event: PointerEvent) -> Reaction {
        if self.menu.is_some() {
            if matches!(
                event,
                PointerEvent::Pressed(..) | PointerEvent::DoubleClicked(..)
            ) {
                self.menu = None;
                self.forms.ml.ask = None;
            }
            return Reaction::default();
        }
        let m = self.modifiers;
        let mut redraw = false;
        match event {
            PointerEvent::Pressed(x, y, b) => {
                self.forms.ml.mouse = (x, y);
                let Some(p) = self.ml_host() else {
                    return Reaction::default();
                };
                if b == PointerButton::Left {
                    if let Some(node) = p.splitter_at(x, y) {
                        if let Some((size, vertical)) = p.split_size(node) {
                            self.forms.ml.press = Some(Press::Splitter {
                                node,
                                at: (x, y),
                                size,
                                vertical,
                            });
                            return Reaction::default();
                        }
                    }
                    // F6b (BUG-040): eingebaute Bildlaufleisten der Tabelle
                    if let Some(r) = self.ml_bar_press(x, y) {
                        return r;
                    }
                    if let Some(k) = self.ml_tab_at(x, y) {
                        if k != self.forms.ml.source && k < SOURCES.len() {
                            self.forms.ml.source = k;
                            self.forms.ml.select_node(None);
                            redraw = self.ml_redraw();
                        }
                        return Reaction {
                            redraw,
                            ..Reaction::default()
                        };
                    }
                }
                let hit = self.ml_host().and_then(|f| f.library_hit(x, y));
                if let Some(hit) = hit {
                    return self.ml_list_press(hit, x, y, b, m);
                }
            }
            PointerEvent::DoubleClicked(x, y) => {
                let hit = self.ml_host().and_then(|f| f.library_hit(x, y));
                if let Some(LibraryHit::Row(k)) = hit {
                    self.forms.ml.press = None;
                    let ml = &self.forms.ml;
                    // Lesezeichen: dieses abspielen (an seiner Stelle)
                    if let Some(&b) = ml.bookmark_rows.get(k).filter(|_| ml.source == 1) {
                        return Reaction {
                            redraw: self.play_bookmark(b),
                            ..Default::default()
                        };
                    }
                    let paths = if ml.view.is_selected(k) {
                        ml.selected_paths()
                    } else {
                        vec![ml.paths[k].clone()]
                    };
                    return Reaction {
                        redraw: self.ml_send(&paths, None, true),
                        ..Default::default()
                    };
                }
                if hit.is_some() {
                    return Reaction::default();
                }
            }
            PointerEvent::Moved(x, y) => {
                self.forms.ml.mouse = (x, y);
                match self.forms.ml.press.clone() {
                    Some(Press::Splitter {
                        node,
                        at,
                        size,
                        vertical,
                    }) => {
                        let d = if vertical { x - at.0 } else { y - at.1 };
                        let changed = self
                            .ml_host_mut()
                            .is_some_and(|f| f.set_split_size(node, size + d));
                        if changed {
                            let now = self.ml_host().and_then(|f| f.split_size(node)).map(|s| s.0);
                            self.forms.ml.split = now;
                            redraw = self.ml_redraw();
                        }
                        return Reaction {
                            redraw,
                            ..Reaction::default()
                        };
                    }
                    Some(Press::Bar { bar, grab }) => {
                        return Reaction {
                            redraw: self.ml_bar_drag(bar, grab, x, y),
                            ..Reaction::default()
                        };
                    }
                    Some(Press::Column { col, at, width }) => {
                        let changed = self.forms.ml.set_column_width(col, width + x - at);
                        return Reaction {
                            redraw: changed && self.ml_redraw(),
                            ..Reaction::default()
                        };
                    }
                    Some(Press::Row { at, .. }) | Some(Press::Node { at, .. }) => {
                        if (x - at.0).abs() >= DRAG_THRESHOLD || (y - at.1).abs() >= DRAG_THRESHOLD
                        {
                            match self.forms.ml.press.as_mut() {
                                Some(Press::Row { dragging, .. })
                                | Some(Press::Node { dragging, .. }) => *dragging = true,
                                _ => {}
                            }
                        }
                        return Reaction::default();
                    }
                    None => {}
                }
            }
            PointerEvent::Released(x, y, PointerButton::Left) => {
                if let Some(press) = self.forms.ml.press.take() {
                    return self.ml_release(press, x, y);
                }
            }
            PointerEvent::Cancel => {
                if self.forms.ml.press.take().is_some() {
                    return Reaction::default();
                }
            }
            PointerEvent::Wheel(x, y, n) => {
                let (hit, on_hbar) = self
                    .ml_host()
                    .map(|f| {
                        let hbar = f.library_metrics().hbar;
                        (
                            f.library_hit(x, y),
                            hbar.is_some_and(|b| b.bar.contains(x, y)),
                        )
                    })
                    .unwrap_or((None, false));
                if let Some(hit) = hit {
                    // über der waagerechten Leiste waagerecht (F6b)
                    return Reaction {
                        redraw: self.ml_wheel(hit, n, m.shift || on_hbar),
                        ..Reaction::default()
                    };
                }
            }
            _ => {}
        }
        // N0: eingebettet gehen die übrigen Ereignisse an das Hauptformular (Aufrufer)
        if self.ml_embedded() {
            self.forms.ml.unhandled = true;
            return Reaction {
                redraw,
                ..Reaction::default()
            };
        }
        // übrige Ereignisse an das Formular (Knöpfe, Suchfeld, Fenster ziehen) – BUG-146: an
        // das Formular, das die Bibliothek zeigt (auch das per Skript abgedockte im eigenen
        // Fenster; vorher immer das des Bibliotheksfensters)
        let undocked = self.ml_undocked_name().is_some();
        let Some(f) = self.ml_host_mut() else {
            return Reaction::default();
        };
        let resp = form_pointer(f, event);
        let errors = f.take_script_errors();
        // `ScrollBar` des Skins an Tabelle bzw. Baum (F6b, BUG-040)
        let scrolled = f.take_library_scroll();
        if resp.redraw {
            if undocked {
                self.undock_touch();
            } else if let Some(p) = self.ml_pane() {
                p.generation += 1;
            }
        }
        if let Some((table, row)) = scrolled {
            let v = &mut self.forms.ml.view;
            if table {
                v.scroll = row.min(v.rows.len().saturating_sub(1));
            } else {
                v.tree_scroll = row.min(v.tree.len().saturating_sub(1));
            }
            redraw = self.ml_redraw();
        }
        let mut r = Reaction {
            redraw: resp.redraw || redraw,
            start_drag: resp.window_drag_started,
            move_by: resp.move_window,
            ..Reaction::default()
        };
        if resp.acted {
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        // F6b (BUG-039): Menü eines Knopfs (Gruppierungsvorlagen u. a.) unter dem Knopf
        if let Some(req) = resp.menu {
            match req {
                MenuRequest::Button(PopupMenu::GroupingPresets, x, y) => {
                    self.forms.ml.menu_request = Some((MlMenu::Grouping, (x, y)));
                }
                req => {
                    self.menu_request = Some((req, Some(self.ml_window_key().unwrap_or(ML_KEY))))
                }
            }
            r.start_drag = false;
        }
        // Suchtext (z. B. `Cancel`) und Fokus übernehmen
        r.redraw |= self.ml_sync_search();
        for e in errors {
            eprintln!("Skriptfehler: {e}");
        }
        r
    }

    /// Druck in Baum oder Tabelle.
    fn ml_list_press(
        &mut self,
        hit: LibraryHit,
        x: i32,
        y: i32,
        b: PointerButton,
        m: KeyModifiers,
    ) -> Reaction {
        // Klick in die Liste nimmt dem Suchfeld den Fokus
        if let Some(f) = self.ml_host_mut() {
            f.set_search_focus(false);
        }
        // Stern in „Rating“/„User Rating“ (W4, Antwort 227): Zeile wählen und bewerten wie das
        // Element `Rating` (Klick auf den Stern der aktuellen Bewertung setzt 0)
        if let (LibraryHit::Row(k), PointerButton::Left) = (hit, b) {
            let star = self
                .ml_host()
                .and_then(|f| f.library_rating_at(x, y))
                .filter(|&(row, _)| row == k)
                .map(|(_, s)| s);
            let path = self.forms.ml.paths.get(k).cloned();
            if let (Some(star), Some(path)) = (star, path) {
                self.forms.ml.select_only(k);
                let current = self.library_rating(&path).unwrap_or(0);
                let new = if star == current { 0 } else { star };
                self.rate_paths(&[path], new);
                return Reaction {
                    redraw: self.ml_redraw(),
                    ..Reaction::default()
                };
            }
        }
        let ml = &mut self.forms.ml;
        match (hit, b) {
            (LibraryHit::TreeAll, PointerButton::Left) => {
                ml.select_letter(None);
                ml.select_node(None);
            }
            // Buchstabe des Index (X6): beschränkt die linke Liste
            (LibraryHit::IndexCell(k), PointerButton::Left) => {
                ml.select_letter(Some(k));
            }
            (LibraryHit::TreeNode(k), PointerButton::Left) => {
                ml.select_node(Some(k));
                ml.press = Some(Press::Node {
                    at: (x, y),
                    dragging: false,
                });
            }
            (LibraryHit::TreeNode(k), PointerButton::Right) => {
                ml.select_node(Some(k));
                ml.menu_request = Some((MlMenu::Context, (x, y)));
            }
            (LibraryHit::TreeAll, PointerButton::Right) => {
                ml.select_node(None);
                ml.menu_request = Some((MlMenu::Context, (x, y)));
            }
            (LibraryHit::Row(k), PointerButton::Left) => {
                let deferred = ml.view.is_selected(k) && !m.ctrl && !m.shift;
                if deferred {
                    ml.view.focus = Some(k);
                } else {
                    ml.click_row(k, m);
                }
                ml.press = Some(Press::Row {
                    row: k,
                    at: (x, y),
                    deferred,
                    dragging: false,
                });
            }
            (LibraryHit::Row(k), PointerButton::Right) => {
                if !ml.view.is_selected(k) {
                    ml.select_only(k);
                }
                ml.menu_request = Some((MlMenu::Context, (x, y)));
            }
            (LibraryHit::Table, PointerButton::Left) => {
                ml.view.selected.iter_mut().for_each(|s| *s = false);
                ml.view.focus = None;
            }
            (LibraryHit::Table | LibraryHit::Tree, PointerButton::Right) => {
                ml.menu_request = Some((MlMenu::Context, (x, y)));
            }
            // BUG-090: Spaltengrenze ziehen
            (LibraryHit::HeaderDivider(c), PointerButton::Left) => {
                let width = jam_skin_engine::column_width(Some(&ml.view), c);
                ml.press = Some(Press::Column {
                    col: c,
                    at: x,
                    width,
                });
                return Reaction::default();
            }
            // N6 (§3a Nr. 1/6): Kopf sortiert, Filterknopf öffnet das Filtermenü
            (LibraryHit::Header(c), PointerButton::Left) => ml.cycle_sort(c),
            // W-7 (§3c v0.4, BUG-113): Text- und Bereichsfilter als Aufklappfeld unter dem
            // Kopf, links an ihm ausgerichtet
            (LibraryHit::HeaderFilter(c), PointerButton::Left)
                if filter_kind(c) != FilterKind::Choice =>
            {
                let at = self.ml_header_anchor(c, x, y);
                self.ml_filter_open_at(c, at);
            }
            // Filtermenü unter dem Kopf (§3a Nr. 2)
            (LibraryHit::HeaderFilter(c), PointerButton::Left) => {
                let vals = ml.filter_values(c).into_iter().map(|(v, _)| v).collect();
                ml.filter_menu = Some((c, vals));
                let at = self.ml_header_anchor(c, x, y);
                let ml = &mut self.forms.ml;
                ml.menu_request = Some((MlMenu::Filter(c), at));
            }
            _ => {}
        }
        Reaction {
            redraw: self.ml_redraw(),
            ..Reaction::default()
        }
    }

    /// Loslassen nach einem Druck im Fenster.
    fn ml_release(&mut self, press: Press, x: i32, y: i32) -> Reaction {
        let mut r = Reaction::default();
        match press {
            Press::Splitter { .. } | Press::Bar { .. } | Press::Column { .. } => {}
            Press::Row {
                row,
                deferred,
                dragging,
                ..
            } => {
                if dragging {
                    let paths = self.forms.ml.selected_paths();
                    r.redraw = self.ml_drop(&paths, x, y);
                } else if deferred {
                    self.forms.ml.select_only(row);
                    r.redraw = self.ml_redraw();
                }
            }
            Press::Node { dragging, .. } => {
                if dragging {
                    let paths = self.forms.ml.paths.clone();
                    r.redraw = self.ml_drop(&paths, x, y);
                }
            }
        }
        r
    }

    /// BUG-090: Mauszeiger ↔ über einer Spaltengrenze der Bibliothekstabelle und während sie
    /// gezogen wird – im eigenen Fenster (`ML_KEY`) und eingebettet (Hauptfenster).
    pub(super) fn ml_cursor_hint(
        &self,
        key: Option<u64>,
        x: i32,
        y: i32,
    ) -> Option<jam_render::window::CursorHint> {
        let mine = key == self.ml_window_key();
        if !mine {
            return None;
        }
        let on = matches!(self.forms.ml.press, Some(Press::Column { .. }))
            || matches!(
                self.ml_host().and_then(|f| f.library_hit(x, y)),
                Some(LibraryHit::HeaderDivider(_))
            );
        on.then_some(jam_render::window::CursorHint::ColResize)
    }

    /// Druck auf eine eingebaute Bildlaufleiste der Tabelle (F6b, BUG-040) bzw. des Baums
    /// (BUG-087): Knopf eine Zeile bzw. [`WHEEL_PIXELS`], Spur vor/hinter dem Schieber eine
    /// Seite, Schieber ziehen.
    fn ml_bar_press(&mut self, x: i32, y: i32) -> Option<Reaction> {
        let m = self.ml_host()?.library_metrics();
        for kind in [BarKind::TableV, BarKind::TableH, BarKind::TreeV] {
            let Some(b) = kind.of(&m).filter(|b| b.bar.contains(x, y)) else {
                continue;
            };
            let (v, t0, tlen, h0, hlen, step) = if kind.vertical() {
                (y, b.track.y, b.track.h, b.thumb.y, b.thumb.h, 1)
            } else {
                (
                    x,
                    b.track.x,
                    b.track.w,
                    b.thumb.x,
                    b.thumb.w,
                    WHEEL_PIXELS as i32,
                )
            };
            let to = if v < t0 {
                b.pos - step
            } else if v >= t0 + tlen {
                b.pos + step
            } else if (h0..h0 + hlen).contains(&v) {
                self.forms.ml.press = Some(Press::Bar {
                    bar: kind,
                    grab: v - h0,
                });
                return Some(Reaction::default());
            } else if v < h0 {
                b.pos - b.page
            } else {
                b.pos + b.page
            };
            return Some(Reaction {
                redraw: self.ml_set_scroll(kind, to, b.max),
                ..Reaction::default()
            });
        }
        None
    }

    /// Schieber einer eingebauten Leiste mit Griffpunkt `grab` zur Maus ziehen.
    fn ml_bar_drag(&mut self, kind: BarKind, grab: i32, x: i32, y: i32) -> bool {
        let Some(m) = self.ml_host().map(|f| f.library_metrics()) else {
            return false;
        };
        let Some(b) = kind.of(&m) else {
            return false;
        };
        let (v, t0, free) = if kind.vertical() {
            (y, b.track.y, b.track.h - b.thumb.h)
        } else {
            (x, b.track.x, b.track.w - b.thumb.w)
        };
        if free <= 0 || b.max <= 0 {
            return false;
        }
        let at = i64::from((v - grab - t0).clamp(0, free));
        let to = ((at * i64::from(b.max) + i64::from(free) / 2) / i64::from(free)) as i32;
        self.ml_set_scroll(kind, to, b.max)
    }

    /// Bildlauf setzen: Tabelle senkrecht in Zeilen, waagerecht in Pixeln; Baum in Knoten.
    fn ml_set_scroll(&mut self, kind: BarKind, to: i32, max: i32) -> bool {
        let to = to.clamp(0, max.max(0));
        let v = &mut self.forms.ml.view;
        let changed = match kind {
            BarKind::TableV => std::mem::replace(&mut v.scroll, to as usize) != to as usize,
            BarKind::TableH => std::mem::replace(&mut v.hscroll, to) != to,
            BarKind::TreeV => std::mem::replace(&mut v.tree_scroll, to as usize) != to as usize,
        };
        changed && self.ml_redraw()
    }

    /// Ablegen außerhalb des Fensters bei (`x`, `y`) (Fensterkoordinaten): über einer Playlist
    /// des Hauptfensters bzw. der abgelösten Playlist an der Einfügestelle einfügen.
    fn ml_drop(&mut self, paths: &[PathBuf], x: i32, y: i32) -> bool {
        let Some(origin) = self.ml_origin() else {
            return false;
        };
        let (sx, sy) = (origin.0 + x, origin.1 + y);
        let at = self.drop_target(sx, sy);
        match at {
            Some(k) => self.ml_send(paths, Some(k), false),
            None => false,
        }
    }

    /// Einfügestelle in der Playlist unter dem Bildschirmpunkt (`sx`, `sy`).
    pub(super) fn drop_target(&self, sx: i32, sy: i32) -> Option<usize> {
        if let Some(p) = self.pl.as_ref().filter(|p| p.open) {
            if let Some((px, py)) = p.pos {
                let (lx, ly) = (sx - px, sy - py);
                if lx >= 0 && ly >= 0 && lx < p.size.0 as i32 && ly < p.size.1 as i32 {
                    return self.list_form().playlist_drop_index(lx, ly);
                }
            }
        }
        let (mx, my) = self.main_pos?;
        self.form.playlist_drop_index(sx - mx, sy - my)
    }

    /// Bildlauf in Baum oder Tabelle; `true` bei Änderung.
    fn ml_wheel(&mut self, hit: LibraryHit, n: f64, shift: bool) -> bool {
        let metrics = self
            .ml_host()
            .map(|f| f.library_metrics())
            .unwrap_or_default();
        let ml = &mut self.forms.ml;
        let step = |v: usize, len: usize, page: usize| -> usize {
            let d = (-n * WHEEL_ROWS).round() as i64;
            let max = len.saturating_sub(page.max(1)) as i64;
            (v as i64 + d).clamp(0, max.max(0)) as usize
        };
        let changed = match hit {
            LibraryHit::TreeAll | LibraryHit::TreeNode(_) | LibraryHit::Tree => {
                let v = step(ml.view.tree_scroll, ml.view.tree.len(), metrics.tree_rows);
                std::mem::replace(&mut ml.view.tree_scroll, v) != v
            }
            _ if shift => {
                let d = (-n * WHEEL_PIXELS).round() as i32;
                let v = (ml.view.hscroll + d).clamp(0, metrics.max_hscroll);
                std::mem::replace(&mut ml.view.hscroll, v) != v
            }
            _ => {
                let v = step(ml.view.scroll, ml.view.rows.len(), metrics.table_rows);
                std::mem::replace(&mut ml.view.scroll, v) != v
            }
        };
        changed && self.ml_redraw()
    }

    /// Dateien zur aktiven Playlist: an Stelle `at` (sonst ans Ende); mit `play` den ersten
    /// neuen Eintrag abspielen. `true` bei Änderung.
    pub fn ml_send(&mut self, paths: &[PathBuf], at: Option<usize>, play: bool) -> bool {
        if paths.is_empty() {
            return false;
        }
        if at.is_none() {
            return if play {
                self.open_paths(paths)
            } else {
                self.add_paths(paths) > 0
            };
        }
        let c = jam_session::collect::collect(paths, jam_playlist::text::DEFAULT_FALLBACK);
        if c.entries.is_empty() {
            return false;
        }
        let Some(live) = self.live.as_mut() else {
            return self.add_paths(paths) > 0;
        };
        let s = &mut live.session;
        let id = match shown_playlist(s) {
            Some(id) => id,
            None => {
                let id = s.playlists.create("Default");
                let _ = s.playlists.set_active(id);
                id
            }
        };
        let Ok(list) = s.playlists.get_mut(id) else {
            return false;
        };
        let ids = match list.insert(at.unwrap_or(usize::MAX), c.entries) {
            Ok(ids) => ids,
            Err(e) => {
                eprintln!("Playlist nicht geändert: {e}");
                return false;
            }
        };
        s.refresh();
        if play {
            if let Some(&e) = ids.first() {
                s.play_item(jam_playlist::ItemRef {
                    playlist: id,
                    entry: e,
                });
            }
        }
        self.update();
        true
    }

    /// Taste im Bibliotheksfenster.
    pub(super) fn ml_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let redraw = Reaction {
            redraw: true,
            ..Reaction::default()
        };
        let m = self.modifiers;
        if self.menu.is_some() {
            return k.map_or_else(Reaction::default, |k| self.key(k));
        }
        if let Some(target) = self.ml_search_focused() {
            return self.ml_search_key(target, k, text);
        }
        match k {
            Some(Key::Char('f')) if m.ctrl => {
                if self
                    .ml_search_owner_mut()
                    .map(|f| f.set_search_focus_for(SearchTarget::Table, true))
                    .is_some()
                {
                    self.forms.ml.search.select_all();
                    self.ml_redraw();
                }
                redraw
            }
            Some(k) => self.ml_list_key(k),
            None => Reaction::default(),
        }
    }

    /// Tasten der Tabelle: Pfeile, Bild, Pos1/Ende wählen; Eingabe spielt; Entf entfernt (mit
    /// Nachfrage); Strg+A wählt alles; andere wie im Hauptfenster.
    fn ml_list_key(&mut self, k: Key) -> Reaction {
        let m = self.modifiers;
        let page = self
            .ml_host()
            .map(|f| f.library_metrics().table_rows)
            .unwrap_or(1)
            .max(1);
        let len = self.forms.ml.paths.len();
        let cur = self.forms.ml.view.focus;
        let target = match k {
            Key::Up => Some(cur.map_or(0, |c| c.saturating_sub(1))),
            Key::Down => Some(cur.map_or(0, |c| c + 1)),
            Key::PageUp => Some(cur.map_or(0, |c| c.saturating_sub(page))),
            Key::PageDown => Some(cur.map_or(0, |c| c + page)),
            Key::Home if !m.ctrl || len > 0 => Some(0),
            Key::End => Some(len.saturating_sub(1)),
            Key::Enter => {
                return Reaction {
                    redraw: self.ml_send_selected(true),
                    ..Reaction::default()
                };
            }
            Key::Delete => {
                self.ml_ask_remove_selected();
                return Reaction::default();
            }
            Key::Char('a') if m.ctrl => {
                let ml = &mut self.forms.ml;
                ml.view.selected = vec![true; len];
                return Reaction {
                    redraw: self.ml_redraw(),
                    ..Reaction::default()
                };
            }
            _ => return self.key(k),
        };
        let Some(t) = target.filter(|_| len > 0).map(|t| t.min(len - 1)) else {
            return Reaction::default();
        };
        let ml = &mut self.forms.ml;
        if m.shift {
            ml.click_row(
                t,
                KeyModifiers {
                    shift: true,
                    ..KeyModifiers::default()
                },
            );
        } else {
            ml.select_only(t);
        }
        // Fokus sichtbar halten
        if t < ml.view.scroll {
            ml.view.scroll = t;
        } else if t >= ml.view.scroll + page {
            ml.view.scroll = t + 1 - page;
        }
        Reaction {
            redraw: self.ml_redraw(),
            ..Reaction::default()
        }
    }

    /// BUG-119: Liste, deren Suchfeld in der Bibliothek den Eingabefokus hat (Tabelle oder
    /// Baum).
    pub(super) fn ml_search_focused(&self) -> Option<SearchTarget> {
        self.ml_host()?
            .focused_search()
            .filter(|t| *t != SearchTarget::Playlist)
    }

    /// Hat im Hauptfenster ein Suchfeld der eingebetteten Bibliothek den Fokus (BUG-119)?
    pub(super) fn ml_embedded_search(&self) -> bool {
        self.ml_embedded() && self.ml_search_focused().is_some()
    }

    /// Formular, das den Zustand der Bibliothekssuchen hält: eingebettet das Hauptformular
    /// (es gibt ihn an die eingebetteten weiter), per Skript abgedockt das abgedockte
    /// Formular (BUG-146), sonst das Bibliotheksfenster (BUG-119).
    fn ml_search_owner_mut(&mut self) -> Option<&mut jam_skin_engine::Form> {
        if self.ml_embedded() {
            Some(&mut self.form)
        } else if let Some(n) = self.ml_undocked_name() {
            self.form.undocked_form_mut(&n)
        } else {
            self.forms.library.as_mut().map(|p| &mut p.form)
        }
    }

    /// Editor der Schnellsuche der Liste `t` (Tabelle bzw. Baum).
    fn ml_search_edit(&mut self, t: SearchTarget) -> &mut TextEdit {
        match t {
            SearchTarget::Tree => &mut self.forms.ml.tree_search,
            _ => &mut self.forms.ml.search,
        }
    }

    /// Taste im Suchfeld der Tabelle bzw. des Baums (BUG-119: Esc leert nur dieses Feld).
    pub(super) fn ml_search_key(
        &mut self,
        target: SearchTarget,
        k: Option<Key>,
        text: Option<&str>,
    ) -> Reaction {
        let redraw = Reaction {
            redraw: true,
            ..Reaction::default()
        };
        let m = self.modifiers;
        if let (Some(t), false) = (text, m.ctrl) {
            self.ml_search_edit(target).insert(t);
            self.ml_search_changed_for(target);
            return redraw;
        }
        let Some(k) = k else {
            return Reaction::default();
        };
        let e = self.ml_search_edit(target);
        match k {
            Key::Escape if !e.text.is_empty() => *e = TextEdit::new("", false),
            Key::Escape | Key::Tab => {
                if let Some(f) = self.ml_search_owner_mut() {
                    f.set_search_focus_for(target, false);
                }
            }
            Key::Left => e.left(m.shift),
            Key::Right => e.right(m.shift),
            Key::Home => e.home(m.shift),
            Key::End => e.end(m.shift),
            Key::Backspace => e.backspace(),
            Key::Delete => e.delete(),
            Key::Char('a') if m.ctrl => e.select_all(),
            // Antwort 555: im Suchfeld des Baums bewegen die Pfeiltasten die Baumauswahl
            Key::Up | Key::Down | Key::PageUp | Key::PageDown if target == SearchTarget::Tree => {
                let ml = &mut self.forms.ml;
                let n = ml.nodes.len();
                if n > 0 {
                    let step: i64 = match k {
                        Key::Up => -1,
                        Key::Down => 1,
                        Key::PageUp => -10,
                        _ => 10,
                    };
                    let cur = ml.node.map_or(-1, |c| c as i64);
                    let next = (cur + step).clamp(0, n as i64 - 1) as usize;
                    ml.select_node(Some(next));
                    self.update();
                }
                return redraw;
            }
            Key::Enter | Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                return self.ml_list_key(k);
            }
            _ => return self.key(k),
        }
        self.ml_search_changed_for(target);
        redraw
    }

    /// Text der Schnellsuche der Tabelle an das Formular und neu filtern.
    #[cfg(test)]
    pub(super) fn ml_search_changed(&mut self) {
        self.ml_search_changed_for(SearchTarget::Table);
    }

    /// Text der Schnellsuche der Liste `t` (Tabelle bzw. Baum) an das Formular und neu
    /// filtern (BUG-119).
    pub(super) fn ml_search_changed_for(&mut self, t: SearchTarget) {
        let e = self.ml_search_edit(t);
        let (text, cursor) = (e.text.clone(), e.cursor);
        if let Some(f) = self.ml_search_owner_mut() {
            f.set_search_text_for(t, &text, cursor);
        }
        if let Some(p) = self.forms.library.as_mut() {
            p.generation += 1;
        }
        // BUG-146: auch das Fenster der per Skript abgedockten Bibliothek
        self.undock_touch();
        self.forms.ml.view.scroll = 0;
        self.update();
    }

    /// Nach Mausereignissen: Suchtext des Formulars (z. B. nach `Cancel`) übernehmen.
    pub(super) fn ml_sync_search(&mut self) -> bool {
        let Some(f) = self.ml_host() else {
            return false;
        };
        // BUG-119: Tabelle und Baum je für sich (z. B. nach `<Edit>.Cancel`)
        let table = f.quick_search_for(SearchTarget::Table).text.clone();
        let tree = f.quick_search_for(SearchTarget::Tree).text.clone();
        let mut changed = false;
        if table != self.forms.ml.search.text {
            self.forms.ml.search = TextEdit::new(&table, false);
            changed = true;
        }
        if tree != self.forms.ml.tree_search.text {
            self.forms.ml.tree_search = TextEdit::new(&tree, false);
            changed = true;
        }
        if changed {
            self.update();
        }
        changed
    }

    /// Entfernen der Auswahl erfragen: im Reiter „Lesezeichen“ die Lesezeichen (BUG-102 –
    /// vorher wurden dort die Dateien aus der Bibliothek ausgeschlossen), sonst die Titel.
    fn ml_ask_remove_selected(&mut self) {
        if self.forms.ml.source == 1 {
            let b = self.forms.ml.selected_bookmarks();
            if !b.is_empty() {
                let at = self.forms.ml.mouse;
                self.forms.ml.menu_request = Some((MlMenu::AskRemoveBookmarks(b), at));
            }
            return;
        }
        let paths = self.forms.ml.selected_paths();
        self.ml_ask_remove(paths, None);
    }

    /// Auswahl abspielen bzw. an die Playlist anhängen; im Reiter „Lesezeichen“ das erste
    /// Lesezeichen abspielen bzw. die Lesezeichen als Einträge anhängen (auch Adressen).
    fn ml_send_selected(&mut self, play: bool) -> bool {
        if self.forms.ml.source == 1 {
            let b = self.forms.ml.selected_bookmarks();
            if play {
                return b.first().is_some_and(|&k| self.play_bookmark(k));
            }
            return self.append_bookmarks(&b) > 0;
        }
        let paths = self.forms.ml.selected_paths();
        self.ml_send(&paths, None, play)
    }

    /// Nachfrage vor dem Entfernen (als Menü an der Maus bzw. an `at`).
    fn ml_ask_remove(&mut self, paths: Vec<PathBuf>, at: Option<(i32, i32)>) {
        if paths.is_empty() {
            return;
        }
        let at = at.unwrap_or(self.forms.ml.mouse);
        self.forms.ml.menu_request = Some((MlMenu::AskRemove(paths), at));
    }

    /// Dateien aus der Bibliothek entfernen (nicht von der Platte); Zahl der entfernten.
    pub fn ml_remove(&mut self, paths: &[PathBuf]) -> usize {
        let Some(lib) = self.library.as_ref() else {
            return 0;
        };
        let n = lib.exclude(paths);
        self.forms.ml.view.selected.clear();
        self.forms.ml.view.focus = None;
        self.forms.ml.invalidate();
        self.ml_redraw();
        n
    }

    /// Einträge eines Bibliotheksmenüs.
    pub(super) fn ml_menu_items(&self, menu: &MlMenu) -> Vec<MenuItem> {
        let ml = &self.forms.ml;
        match menu {
            MlMenu::Grouping => GROUPINGS
                .iter()
                .enumerate()
                .map(|(k, (name, _))| {
                    MenuItem::new(&format!("ml.group:{k}"), tr(name))
                        .mark(Mark::Radio, k == ml.grouping)
                })
                .collect(),
            MlMenu::Filter(c) => {
                let vals = ml.filter_values(*c);
                let all = vals.iter().all(|(_, on)| *on);
                let mut items =
                    vec![MenuItem::new("ml.filter.all", tr("ml.filter.all"))
                        .toggle(Toggle::All, all)];
                for (k, (v, on)) in vals.iter().enumerate() {
                    let text = if v.is_empty() {
                        tr("ml.filter.empty")
                    } else {
                        v
                    };
                    items
                        .push(MenuItem::new(&format!("ml.fv:{k}"), text).toggle(Toggle::Item, *on));
                }
                items.push(MenuItem::separator());
                items.push(MenuItem::new("ml.filter.ok", tr("ml.filter.ok")).bold());
                items.push(MenuItem::new("ml.filter.cancel", tr("ml.filter.cancel")));
                items
            }
            MlMenu::AskRemoveBookmarks(b) => vec![
                MenuItem::new(
                    "ml.ask",
                    &trf("ml.ask.remove_bookmarks", &[("n", &b.len().to_string())]),
                )
                .enabled(false),
                MenuItem::separator(),
                MenuItem::new("ml.remove.yes", tr("ml.ask.yes")).bold(),
                MenuItem::new("ml.remove.no", tr("ml.ask.no")),
            ],
            MlMenu::AskRemove(paths) => vec![
                MenuItem::new(
                    "ml.ask",
                    &trf("ml.ask.remove", &[("n", &paths.len().to_string())]),
                )
                .enabled(false),
                MenuItem::separator(),
                MenuItem::new("ml.remove.yes", tr("ml.ask.yes")).bold(),
                MenuItem::new("ml.remove.no", tr("ml.ask.no")),
            ],
            MlMenu::Context => {
                let any = !ml.selected_paths().is_empty();
                let local = ml.source == 0 && self.library.is_some();
                let marks = ml.source == 1 && !ml.selected_bookmarks().is_empty();
                let rating = ml
                    .selected_paths()
                    .first()
                    .and_then(|p| self.library.as_ref()?.rating(p))
                    .unwrap_or(0);
                let stars = super::libctl::rating_items("ml.rate:", rating);
                vec![
                    MenuItem::new("ml.play", tr("ml.menu.play"))
                        .shortcut(tr("key.enter"))
                        .bold()
                        .glyph(4)
                        .enabled(any),
                    MenuItem::new("ml.add", tr("ml.menu.add"))
                        .glyph(17)
                        .enabled(any),
                    MenuItem::separator(),
                    MenuItem::new("ml.info", tr("ml.menu.info"))
                        .glyph(3)
                        .enabled(any),
                    MenuItem::submenu("ml.rating", tr("ml.menu.rating"), stars)
                        .enabled(any && local),
                    MenuItem::new("ml.locate", tr("ml.menu.locate"))
                        .glyph(5)
                        .enabled(any),
                    // X4: Konverter für die gewählten Titel
                    MenuItem::new("ml.convert", tr("menu.convert")).enabled(any),
                    MenuItem::separator(),
                    MenuItem::new("ml.add_folder", tr("ml.menu.add_folder"))
                        .enabled(self.library.is_some()),
                    // BUG-102: im Reiter „Lesezeichen“ entfernt der Eintrag die Lesezeichen
                    if ml.source == 1 {
                        MenuItem::new("ml.remove", tr("ml.menu.remove_bookmarks"))
                    } else {
                        MenuItem::new("ml.remove", tr("ml.menu.remove"))
                    }
                    .shortcut(tr("key.delete"))
                    .glyph(15)
                    .enabled((any && local) || marks),
                ]
            }
        }
    }

    /// Gewünschtes Bibliotheksmenü öffnen (bei der Abfrage der Menüfenster).
    pub(super) fn ml_open_menu(&mut self, env: &PopupEnv) -> bool {
        let Some((menu, (x, y))) = self.forms.ml.menu_request.take() else {
            return false;
        };
        let origin = match (env.positions, self.ml_origin()) {
            (true, Some(p)) => p,
            _ => env.origin,
        };
        let (sx, sy, sw, sh) = env.screen;
        let screen = Rect::new(sx, sy, sw as i32, sh as i32);
        let items = self.ml_menu_items(&menu);
        self.forms.ml.ask_bookmarks = match &menu {
            MlMenu::AskRemoveBookmarks(b) => Some(b.clone()),
            _ => None,
        };
        self.forms.ml.ask = match menu {
            MlMenu::AskRemove(p) => Some(p),
            _ => None,
        };
        // N0: eingebettet gehört das Menü zum Hauptfenster; BUG-137: abgedockt seinem Fenster
        self.menu_parent = self.ml_window_key();
        self.menu = Some(MenuStack::open(
            self.form.menu_look(),
            items,
            (origin.0 + x, origin.1 + y),
            screen,
        ));
        true
    }

    /// Befehl aus einem Bibliotheksmenü.
    pub(super) fn ml_menu_command(&mut self, id: &str) -> Reaction {
        let mut r = Reaction::default();
        let paths = self.forms.ml.selected_paths();
        match id {
            "ml.play" => r.redraw = self.ml_send_selected(true),
            "ml.add" => r.redraw = self.ml_send_selected(false),
            "ml.info" => return self.open_info_paths(paths, 0),
            "ml.locate" => {
                if let Some(p) = paths.first() {
                    super::menus::open_folder(p);
                }
            }
            "ml.add_folder" => self.start_library_chooser(),
            "ml.convert" => r.redraw = self.conv_open(paths),
            "ml.remove" => self.ml_ask_remove_selected(),
            "ml.remove.yes" => {
                if let Some(b) = self.forms.ml.ask_bookmarks.take() {
                    r.redraw = self.remove_bookmarks(&b) > 0;
                    self.forms.ml.view.selected.clear();
                    self.forms.ml.view.focus = None;
                } else if let Some(p) = self.forms.ml.ask.take() {
                    r.redraw = self.ml_remove(&p) > 0;
                }
            }
            "ml.remove.no" => {
                self.forms.ml.ask = None;
                self.forms.ml.ask_bookmarks = None;
            }
            "ml.filter.cancel" => self.forms.ml.filter_menu = None,
            "ml.filter.ok" => {
                let ml = &mut self.forms.ml;
                if let Some((c, values)) = ml.filter_menu.take() {
                    let shown: BTreeSet<String> = std::mem::take(&mut ml.menu_checked)
                        .iter()
                        .filter_map(|id| id.strip_prefix("ml.fv:")?.parse::<usize>().ok())
                        .filter_map(|k| values.get(k).cloned())
                        .collect();
                    ml.set_filter(c, &values, &shown);
                    r.redraw = self.ml_redraw();
                }
            }
            _ => {
                if let Some(g) = id.strip_prefix("ml.group:").and_then(|g| g.parse().ok()) {
                    if self.forms.ml.set_grouping(g) {
                        r.redraw = self.ml_redraw();
                    }
                } else if let Some(n) = id.strip_prefix("ml.rate:").and_then(|n| n.parse().ok()) {
                    r.redraw = self.rate_paths(&paths, n);
                }
            }
        }
        r
    }

    /// Bewertung setzen (Bibliothek; in die Datei nach der Einstellung).
    /// Aktionen des Bibliotheksfensters; `false`, wenn `a` keine davon ist.
    pub(super) fn ml_command(&mut self, a: &str, r: &mut Reaction) -> bool {
        let paths = || self.forms.ml.selected_paths();
        match a {
            // R2c (BUG-058): eingebettet klappt `winvis` den Dock-Bereich auf bzw. zu
            "MusicLibraryFrame.Visible"
                if self.form.docked_shown(&self.ml_docked_name()).is_some() =>
            {
                return false
            }
            "MusicLibraryFrame.Visible" => {
                let open = !self.library_open();
                r.redraw |= self.set_library_open(open);
            }
            "acMLAddFiles" => self.start_library_chooser(),
            "acMLTableDeleteSelected" => self.ml_ask_remove_selected(),
            "acMLGroupingTreeDeleteSelected" => {
                // Inhalt des gewählten Knotens (ohne Knoten: nichts)
                if self.forms.ml.node.is_some() {
                    let p = self.forms.ml.paths.clone();
                    self.ml_ask_remove(p, None);
                }
            }
            "acMLTableFileFolder" => {
                if let Some(p) = paths().first() {
                    super::menus::open_folder(p);
                }
            }
            "acMLPlaySelectedFiles" => r.redraw |= self.ml_send_selected(true),
            "acMLSendFilesToActivePlaylist" => r.redraw |= self.ml_send_selected(false),
            "acMLTableFocusedItemShowQTE" => {
                let p = paths();
                let rr = self.open_info_paths(p, 0);
                r.redraw |= rr.redraw;
            }
            "prvMusicLibraryManager.GroupingPresets" | "MLTable.GroupMode" => {
                let at = self.forms.ml.mouse;
                self.forms.ml.menu_request = Some((MlMenu::Grouping, at));
            }
            "prvMusicLibraryManager.BackgroundTaskCancelAction" => {
                if let Some(l) = &self.library {
                    l.request_cancel();
                }
                r.redraw = true;
            }
            // BUG-119: Klick ins Suchfeld der Tabelle bzw. des Baums (Fokus setzt auch die
            // Engine); `Playlist.QuickSearch` das der Playlist
            "MLTable.QuickSearch" => {
                if let Some(f) = self.ml_search_owner_mut() {
                    r.redraw |= f.set_search_focus_for(SearchTarget::Table, true);
                }
            }
            "MLGroupingTree.QuickSearch" => {
                if let Some(f) = self.ml_search_owner_mut() {
                    r.redraw |= f.set_search_focus_for(SearchTarget::Tree, true);
                }
            }
            "Playlist.QuickSearch" => {
                r.redraw |= self.form.set_search_focus(true);
            }
            _ => return false,
        }
        true
    }

    /// Ordner in die Bibliothek aufnehmen (auch erneut: vorher entfernte Titel dort wieder
    /// zulassen).
    pub(super) fn ml_include_folders(&self, paths: &[PathBuf]) {
        if let Some(l) = &self.library {
            for p in paths.iter().filter(|p| p.is_dir()) {
                l.include_folder(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::super::tests_support::wav;
    use super::super::{load_skin, MAIN_FORM};
    use crate::testskin;
    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_library::{LibraryService, Scanned};
    use jam_render::window::PopupEnv;
    use jam_session::Session;
    use std::sync::Arc;

    const ENV: PopupEnv = PopupEnv {
        origin: (0, 0),
        screen: (0, 0, 1600, 1000),
        positions: true,
        pointer: None,
    };

    struct Fixture {
        win: FormWindow,
        lib: Arc<LibraryService>,
        dir: PathBuf,
        files: Vec<PathBuf>,
        _pipe: jam_audio::OutputPipe,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.lib.shutdown();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// Fenster mit dem Test-Skin (Formulare) und einer Bibliothek aus `tracks` (Interpret,
    /// Album, Titel) als echte WAV-Dateien; Bibliotheksfenster offen und gezeichnet.
    fn fixture(tag: &str, tracks: &[(&str, &str, &str)]) -> Fixture {
        fixture_skin(tag, tracks, &testskin::acs5_forms(), true)
    }

    fn fixture_skin(
        tag: &str,
        tracks: &[(&str, &str, &str)],
        skin_bytes: &[u8],
        open_window: bool,
    ) -> Fixture {
        let dir = std::env::temp_dir().join(format!("jam-w2-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("m")).unwrap();
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        session.playlists.create("Default");
        let (skin, _) = load_skin(skin_bytes).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        let (lib, warn) = LibraryService::open(Some(dir.join("library.json")));
        assert_eq!(warn, None);
        let lib = Arc::new(lib);
        win.set_library(lib.clone());
        assert!(lib.wait_idle(Duration::from_secs(30)));
        let mut files = Vec::new();
        for (k, (artist, album, title)) in tracks.iter().enumerate() {
            let p = dir.join("m").join(format!("{k:02} {title}.wav"));
            wav(&p, 8000, 10, title);
            lib.write(|l| {
                l.apply_scanned(
                    Scanned {
                        path: p.clone(),
                        size: 1000 + k as u64,
                        mtime_ns: 1,
                        fingerprint: k as u64,
                        format: Some("WAV".into()),
                        duration_ms: Some(60_000),
                        tags: jam_library::model::Tags {
                            title: (*title).into(),
                            artist: (*artist).into(),
                            album: (*album).into(),
                            // W-7: Auswahlliste (Genre) in den Filtertests
                            genre: format!("G{}", k + 1).into(),
                            track: Some(k as u32 + 1),
                            ..Default::default()
                        },
                        cover: Default::default(),
                        rating: 0,
                    },
                    1,
                )
            });
            files.push(p);
        }
        if open_window {
            assert!(win.has_library_window());
            assert!(win.set_library_open(true));
            win.extra_moved(ML_KEY, (500, 100));
            assert!(win.render_extra(ML_KEY, testskin::ML_SIZE).is_some());
        }
        Fixture {
            win,
            lib,
            dir,
            files,
            _pipe: pipe,
        }
    }

    /// Liegt der Treffer in der Tabelle (sonst im Baum)? `library_hit` baut die Liste bei
    /// jeder Abfrage neu auf; die Suchen fragen darum nur die passende Liste ab (F5b).
    fn in_table(want: LibraryHit) -> bool {
        matches!(want, LibraryHit::Row(_) | LibraryHit::Table)
    }

    /// Erster Punkt in `r` mit dem Treffer `want` (zeilenweise gesucht).
    fn point_of(f: &jam_skin_engine::Form, want: LibraryHit) -> (i32, i32) {
        if let Some(r) = f.library_rect(in_table(want)) {
            for y in r.y..r.bottom() {
                let x = r.x + 20;
                if f.library_hit(x, y) == Some(want) {
                    return (x, y);
                }
            }
        }
        panic!("{want:?} nicht gefunden");
    }

    fn click(win: &mut FormWindow, (x, y): (i32, i32)) -> Reaction {
        win.extra_pointer(ML_KEY, PointerEvent::Pressed(x, y, PointerButton::Left));
        win.extra_pointer(ML_KEY, PointerEvent::Released(x, y, PointerButton::Left))
    }

    fn rerender(win: &mut FormWindow) {
        win.update();
        assert!(win.render_extra(ML_KEY, testskin::ML_SIZE).is_some());
    }

    fn info(win: &FormWindow) -> String {
        win.ml().view.content_info()
    }

    /// N0 (BUG-082, Antwort 531): im Hauptfenster eingebettete Bibliothek (M5-Bauart) – ihr
    /// Inhalt entsteht ohne eigenes Fenster; der Gruppierungsknopf öffnet das Menü am
    /// Hauptfenster, die Wahl wirkt und führt die übersetzte Beschriftung nach; Escape (als
    /// Abbruch und als Taste) schließt das Menü; Klick in den Baum wählt einen Knoten.
    #[test]
    fn embedded_library_loads_groups_and_escape() {
        let mut fx = fixture_skin(
            "embedded",
            &[
                ("River Band", "Flow", "Delta"),
                ("Stone", "Rock", "Granite"),
                ("River Band", "Flow", "Rapids"),
            ],
            &testskin::acs5_forms_embedded_ml(),
            false,
        );
        let win = &mut fx.win;
        win.moved((100, 100));
        let size = win.initial_size();
        win.render(size).unwrap();
        assert!(!win.library_open());
        assert!(win.ml_embedded(), "Bibliothek eingebettet sichtbar");
        win.update();
        assert_eq!(win.ml().view.rows.len(), 3, "Inhalt ohne eigenes Fenster");
        assert_eq!(win.ml().view.grouping, tr("ml.group.none"));
        win.render(size).unwrap();
        let site = win.form.docked_form_rect(ML_FORM).unwrap();
        // Gruppierungsknopf (Lage im eingebetteten Formular = Fenster)
        let (x, y, w, h) = testskin::ML_GROUP_BTN;
        let at = (site.x + x + w / 2, site.y + y + h / 2);
        win.pointer(PointerEvent::Moved(at.0, at.1));
        win.pointer(PointerEvent::Pressed(at.0, at.1, PointerButton::Left));
        win.pointer(PointerEvent::Released(at.0, at.1, PointerButton::Left));
        win.popups(&ENV);
        assert!(win.menu.is_some(), "Gruppierungsmenü offen");
        assert_eq!(win.menu_parent, None, "Menü am Hauptfenster");
        // Escape als Abbruch der Fensterschicht
        win.pointer(PointerEvent::Cancel);
        assert!(win.menu.is_none(), "Escape schließt das Menü");
        // erneut öffnen, Escape als Taste
        win.pointer(PointerEvent::Pressed(at.0, at.1, PointerButton::Left));
        win.pointer(PointerEvent::Released(at.0, at.1, PointerButton::Left));
        win.popups(&ENV);
        assert!(win.menu.is_some());
        win.key(Key::Escape);
        assert!(win.menu.is_none(), "Escape-Taste schließt das Menü");
        // Wahl „Künstler“ wirkt, Beschriftung übersetzt
        win.run_menu_command("ml.group:1");
        win.update();
        assert_eq!(win.ml().view.grouping, tr("ml.group.artist"));
        let labels: Vec<String> = win.ml().view.tree.iter().map(|n| n.label.clone()).collect();
        assert_eq!(labels, ["River Band", "Stone"]);
        // Klick auf den Knoten „Stone“ im eingebetteten Baum
        win.render(size).unwrap();
        let at = point_of(
            win.form.docked_form_named(ML_FORM).unwrap(),
            LibraryHit::TreeNode(1),
        );
        win.pointer(PointerEvent::Pressed(at.0, at.1, PointerButton::Left));
        win.pointer(PointerEvent::Released(at.0, at.1, PointerButton::Left));
        win.update();
        assert_eq!(win.ml().view.tree_selected, Some(1));
        assert_eq!(win.ml().view.rows.len(), 1);
        // Reiter der Datenquellen (Befund Projektinhaber: reagierten eingebettet nicht)
        assert_eq!(win.ml().view.sources.len(), 2, "Quellen des Players");
        let tabs = {
            let f = win.form.docked_form_named(ML_FORM).unwrap();
            (0..f.nodes().len())
                .flat_map(|i| f.tabs(i))
                .collect::<Vec<_>>()
        };
        let second = tabs
            .iter()
            .find(|t| t.index == 1)
            .expect("Reiter „Lesezeichen“");
        let (tx, ty) = (second.clip.x + 2, second.clip.y + second.clip.h / 2);
        assert!(
            site.contains(tx, ty),
            "Reiter im eingebetteten Bereich: {:?}",
            second.clip
        );
        win.pointer(PointerEvent::Pressed(tx, ty, PointerButton::Left));
        win.pointer(PointerEvent::Released(tx, ty, PointerButton::Left));
        assert_eq!(win.ml().source, 1, "Klick auf den Reiter wählt die Quelle");
        // Rad über der Tabelle wird nicht vom Hauptformular verschluckt
        let (wx, wy) = point_of(
            win.form.docked_form_named(ML_FORM).unwrap(),
            LibraryHit::Table,
        );
        assert!(win.ml_wants(PointerEvent::Wheel(wx, wy, -1.0)));
    }

    /// Testfall 1: leere Bibliothek → Infotext „0 / 00:00:00:00 / 0 B“, Baum nur „*“
    /// (ausgewählt); Fenster in der Sitzung; Strg+M und Hauptmenü schalten.
    #[test]
    fn empty_library_rest() {
        let mut fx = fixture("empty", &[]);
        let win = &mut fx.win;
        assert_eq!(info(win), "0 / 00:00:00:00 / 0 B");
        assert!(win.ml().view.tree.is_empty());
        assert_eq!(win.ml().view.tree_selected, None);
        let f = win.ml_form().unwrap();
        let dump = f.dump_rects();
        assert!(dump.contains("0 / 00:00:00:00 / 0 B"), "{dump}");
        assert!(dump.contains("„*“"), "{dump}");
        point_of(f, LibraryHit::TreeAll);
        // Datenquellen und Gruppierung als Pins
        assert_eq!(
            win.ml().view.sources,
            [tr("ml.source.local"), tr("ml.source.bookmarks")]
        );
        assert_eq!(win.ml().view.grouping, tr("ml.group.none"));
        // Fenster: Angaben, Sitzung, Strg+M, Hauptmenü
        let spec = win.ml_spec((0, 0, 1600, 1000)).unwrap();
        assert_eq!(spec.size, testskin::ML_SIZE);
        assert_eq!(spec.pos, Some((500, 100)));
        let l = win.window_layout();
        assert!(l.library_open);
        assert_eq!(l.library.map(|g| (g.x, g.y)), Some((500, 100)));
        win.key_action("library");
        assert!(!win.library_open());
        assert!(!win.window_layout().library_open);
        let item = win
            .main_menu()
            .into_iter()
            .find(|i| i.id == "library")
            .unwrap();
        assert!(item.enabled);
        win.run_menu_command("library");
        assert!(win.library_open());
        // Schließen-Knopf (`MusicLibraryFrame.Visible`)
        rerender(win);
        let (x, y, w, h) = testskin::ML_CLOSE;
        click(win, (x + w / 2, y + h / 2));
        assert!(!win.library_open());
    }

    /// Testfall 2: fünf Einträge, Gruppierung Interpret (Knopf → Menü) → Baum „*“ und zwei
    /// Interpreten; Auswahl filtert die Tabelle; „*“ zeigt wieder alle.
    #[test]
    fn grouping_and_tree_filter() {
        let mut fx = fixture(
            "group",
            &[
                ("River Band", "Flow", "Delta"),
                ("Stone", "Rock", "Granite"),
                ("River Band", "Flow", "Rapids"),
                ("Stone", "Rock", "Pebble"),
                ("River Band", "Mouth", "Estuary"),
            ],
        );
        let win = &mut fx.win;
        assert_eq!(win.ml().view.rows.len(), 5);
        assert_eq!(info(win), "5 / 00:00:05:00 / 4.89 KB");
        // Gruppierungsknopf öffnet das Menü der Vorlagen
        let (x, y, w, h) = testskin::ML_GROUP_BTN;
        click(win, (x + w / 2, y + h / 2));
        assert_eq!(
            win.forms.ml.menu_request.as_ref().map(|m| &m.0),
            Some(&MlMenu::Grouping)
        );
        win.popups(&ENV);
        assert!(win.menu.is_some());
        win.run_menu_command("ml.group:1");
        win.menu = None;
        rerender(win);
        let labels: Vec<&str> = win
            .ml()
            .view
            .tree
            .iter()
            .map(|n| n.label.as_str())
            .collect();
        assert_eq!(labels, ["River Band", "Stone"]);
        assert_eq!(win.ml().view.group_mode, 1);
        assert!(win.ml_form().unwrap().dump_rects().contains("„River Band“"));
        // Knoten „Stone“ filtert
        let at = point_of(win.ml_form().unwrap(), LibraryHit::TreeNode(1));
        click(win, at);
        rerender(win);
        assert_eq!(win.ml().view.tree_selected, Some(1));
        assert_eq!(win.ml().view.rows.len(), 2);
        assert!(win.ml().view.rows.iter().all(|r| r[4] == "Stone"));
        assert_eq!(info(win), "2 / 00:00:02:00 / 1.96 KB");
        // „*“ zeigt wieder alle
        let at = point_of(win.ml_form().unwrap(), LibraryHit::TreeAll);
        click(win, at);
        rerender(win);
        assert_eq!(win.ml().view.rows.len(), 5);
        // Interpret/Album: zwei Ebenen
        win.run_menu_command("ml.group:2");
        rerender(win);
        let tree: Vec<(String, u8)> = win
            .ml()
            .view
            .tree
            .iter()
            .map(|n| (n.label.clone(), n.depth))
            .collect();
        assert_eq!(
            tree,
            [
                ("River Band".to_string(), 0),
                ("Flow".to_string(), 1),
                ("Mouth".to_string(), 1),
                ("Stone".to_string(), 0),
                ("Rock".to_string(), 1),
            ]
        );
        assert_eq!(win.window_layout().library_grouping, Some(2));
    }

    /// Testfall 3: Schnellsuche „riv“ → nur passende Einträge, Infotext passt sich an; Escape
    /// leert.
    #[test]
    fn quick_search_filters() {
        let mut fx = fixture(
            "search",
            &[
                ("River Band", "Flow", "Delta"),
                ("Stone", "Rock", "Granite"),
                ("Stone", "Rivulets", "Pebble"),
            ],
        );
        let win = &mut fx.win;
        let (x, y, w, h) = testskin::ML_SEARCH;
        click(win, (x + w / 2, y + h / 2));
        // BUG-119: Feld der Tabelle (ohne Bindung im Bibliotheksformular)
        let table = jam_skin_engine::SearchTarget::Table;
        assert!(win.ml_form().unwrap().quick_search_for(table).focused);
        win.extra_key(ML_KEY, None, Some("riv"));
        rerender(win);
        assert_eq!(win.ml().view.rows.len(), 2);
        assert_eq!(info(win), "2 / 00:00:02:00 / 1.96 KB");
        assert_eq!(win.ml_form().unwrap().quick_search_for(table).text, "riv");
        assert_eq!(
            win.ml_form().unwrap().quick_search().text,
            "",
            "Playlist unberührt"
        );
        win.extra_key(ML_KEY, Some(Key::Escape), None);
        rerender(win);
        assert_eq!(win.ml().view.rows.len(), 3);
    }

    /// Doppelklick bzw. Eingabe: zur aktiven Playlist und abspielen; Ziehen in die Playlist
    /// fügt an der Ablagestelle ein.
    #[test]
    fn double_click_and_drag_to_playlist() {
        let mut fx = fixture(
            "play",
            &[("A", "X", "Eins"), ("A", "X", "Zwei"), ("B", "Y", "Drei")],
        );
        let files = fx.files.clone();
        let win = &mut fx.win;
        let row0 = point_of(win.ml_form().unwrap(), LibraryHit::Row(0));
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Pressed(row0.0, row0.1, PointerButton::Left),
        );
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Released(row0.0, row0.1, PointerButton::Left),
        );
        win.extra_pointer(ML_KEY, PointerEvent::DoubleClicked(row0.0, row0.1));
        let paths = |win: &mut FormWindow| -> Vec<PathBuf> {
            let s = win.session().unwrap();
            let id = shown_playlist(s).unwrap();
            s.playlists
                .get(id)
                .unwrap()
                .entries()
                .iter()
                .filter_map(|e| {
                    e.location
                        .as_ref()?
                        .as_path()
                        .map(std::path::Path::to_path_buf)
                })
                .collect()
        };
        assert_eq!(paths(win), [files[0].clone()]);
        assert!(win.session().unwrap().nav.current().is_some());
        // Eingabe auf Zeile 3 („Drei“)
        let row2 = point_of(win.ml_form().unwrap(), LibraryHit::Row(2));
        click(win, row2);
        win.extra_key(ML_KEY, Some(Key::Enter), None);
        assert_eq!(paths(win), [files[0].clone(), files[2].clone()]);
        // Ziehen von Zeile 2 („Zwei“) auf die obere Hälfte des ersten Playlist-Eintrags
        win.main_pos = Some((0, 0));
        win.update();
        let mut drop_at = None;
        'find: for y in 0..400 {
            for x in [10, 40] {
                if win.form.playlist_item_at(x, y) == Some(0) {
                    drop_at = Some((x, y));
                    break 'find;
                }
            }
        }
        let (dx, dy) = drop_at.expect("Playlist-Eintrag 0 im Hauptfenster");
        let row1 = point_of(win.ml_form().unwrap(), LibraryHit::Row(1));
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Pressed(row1.0, row1.1, PointerButton::Left),
        );
        win.extra_pointer(ML_KEY, PointerEvent::Moved(row1.0 - 50, row1.1));
        // Fenster bei (500, 100): Bildschirmpunkt (dx, dy) in Fensterkoordinaten
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Released(dx - 500, dy - 100, PointerButton::Left),
        );
        assert_eq!(
            paths(win),
            [files[1].clone(), files[0].clone(), files[2].clone()]
        );
    }

    /// W4 (Antwort 227): Klick auf einen Stern in „Rating“ bzw. „User Rating“ wählt die Zeile
    /// und setzt die Bewertung; Klick auf den Stern der aktuellen Bewertung setzt 0.
    #[test]
    fn rating_click_in_table() {
        let mut fx = fixture("rateclick", &[("A", "X", "Eins"), ("B", "Y", "Zwei")]);
        let files = fx.files.clone();
        let lib = fx.lib.clone();
        let win = &mut fx.win;
        // so weit nach rechts, dass „Rating“ (nach neun Spalten zu je 100) vorn steht
        let max = win.ml_form().unwrap().library_metrics().max_hscroll;
        win.forms.ml.view.hscroll = max.min(900);
        rerender(win);
        let row1 = point_of(win.ml_form().unwrap(), LibraryHit::Row(1));
        let r = win.ml_form().unwrap().library_rect(true).unwrap();
        // je Stern 1…5 der beiden Spalten die erste x-Lage
        let stars: Vec<(i32, u8)> = {
            let f = win.ml_form().unwrap();
            let mut v: Vec<(i32, u8)> = Vec::new();
            for x in r.x..r.right() {
                if let Some((row, s)) = f.library_rating_at(x, row1.1) {
                    assert_eq!(row, 1);
                    if v.last().is_none_or(|l| l.1 != s) {
                        v.push((x, s));
                    }
                }
            }
            v
        };
        let seq: Vec<u8> = stars.iter().map(|s| s.1).collect();
        assert_eq!(
            seq,
            [1, 2, 3, 4, 5, 1, 2, 3, 4, 5],
            "Rating und User Rating {stars:?} {r:?}"
        );
        let last = r.right() - 10;
        assert_eq!(win.ml_form().unwrap().library_rating_at(last, row1.1), None);
        // Stern 3 in „Rating“
        click(win, (stars[2].0 + 1, row1.1));
        assert_eq!(lib.rating(&files[1]), Some(3));
        assert!(win.ml().view.is_selected(1) && !win.ml().view.is_selected(0));
        rerender(win);
        assert_eq!(win.ml().view.rows[1][9], "★★★☆☆");
        // Stern 5 in „User Rating“, dann nochmals: 0
        click(win, (stars[9].0 + 1, row1.1));
        assert_eq!(lib.rating(&files[1]), Some(5));
        click(win, (stars[9].0 + 1, row1.1));
        assert_eq!(lib.rating(&files[1]).unwrap_or(0), 0);
        assert_eq!(
            lib.rating(&files[0]).unwrap_or(0),
            0,
            "andere Zeile unverändert"
        );
    }

    /// Entfernen: nur aus der Bibliothek (Datei bleibt), mit Nachfrage; Kontextmenü.
    #[test]
    fn remove_asks_and_keeps_files() {
        let mut fx = fixture("remove", &[("A", "X", "Eins"), ("B", "Y", "Zwei")]);
        let files = fx.files.clone();
        let lib = fx.lib.clone();
        let win = &mut fx.win;
        let row0 = point_of(win.ml_form().unwrap(), LibraryHit::Row(0));
        // Rechtsklick: Kontextmenü mit den Einträgen nach §3
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Pressed(row0.0, row0.1, PointerButton::Right),
        );
        assert_eq!(
            win.forms.ml.menu_request.as_ref().map(|m| &m.0),
            Some(&MlMenu::Context)
        );
        let ids: Vec<String> = win
            .ml_menu_items(&MlMenu::Context)
            .iter()
            .map(|i| i.id.clone())
            .filter(|i| !i.is_empty())
            .collect();
        for id in [
            "ml.play",
            "ml.add",
            "ml.info",
            "ml.rating",
            "ml.locate",
            "ml.convert",
            "ml.remove",
        ] {
            assert!(ids.iter().any(|i| i == id), "{id} fehlt: {ids:?}");
        }
        win.forms.ml.menu_request = None;
        // Bewertung über das Menü
        win.run_menu_command("ml.rate:4");
        assert_eq!(lib.rating(&files[0]), Some(4));
        rerender(win);
        assert_eq!(win.ml().view.rows[0][10], "★★★★☆");
        // Entf fragt nach; „Abbrechen“ lässt alles
        win.extra_key(ML_KEY, Some(Key::Delete), None);
        win.popups(&ENV);
        assert!(win.menu.is_some());
        win.menu = None;
        win.run_menu_command("ml.remove.no");
        assert_eq!(lib.read(Library::len), 2);
        // Bestätigt: aus der Bibliothek, die Datei bleibt; beim Einlesen übergangen
        win.extra_key(ML_KEY, Some(Key::Delete), None);
        win.popups(&ENV);
        win.menu = None;
        win.run_menu_command("ml.remove.yes");
        assert_eq!(lib.read(Library::len), 1);
        assert!(files[0].exists());
        assert!(lib.read(|l| l.is_excluded(&files[0])));
        rerender(win);
        assert_eq!(win.ml().view.rows.len(), 1);
    }

    /// BUG-100–102, W-3: der Reiter „Lesezeichen“ zeigt auch Adressen (Radio, Podcast-Folge)
    /// mit ihrer Art; Entf entfernt dort die Lesezeichen (mit Nachfrage), nicht die Dateien aus
    /// der Bibliothek.
    #[test]
    fn bookmarks_tab_lists_urls_and_removes_bookmarks() {
        use jam_playlist::{Bookmark, BookmarkKind, Location};
        let mut fx = fixture("bm-remove", &[("A", "X", "Eins"), ("B", "Y", "Zwei")]);
        let files = fx.files.clone();
        let lib = fx.lib.clone();
        let win = &mut fx.win;
        let s = &mut win.live.as_mut().unwrap().session;
        for (name, location, kind) in [
            (
                "Eins bei 0:10",
                Location::File(files[0].clone()),
                BookmarkKind::File,
            ),
            (
                "Sender 90s",
                Location::Url("http://127.0.0.1:9/regc-90s-mp3-192".into()),
                BookmarkKind::Radio,
            ),
            (
                "Folge 3 – Mein Podcast",
                Location::Url("http://127.0.0.1:9/feed/folge-3.mp3".into()),
                BookmarkKind::Podcast,
            ),
        ] {
            s.bookmarks.add(Bookmark {
                name: name.into(),
                location,
                range: None,
                position: Duration::from_secs(10),
                kind,
            });
        }
        win.forms.ml.source = 1;
        rerender(win);
        let rows = win.ml().view.rows.clone();
        let col = |c: usize| rows.iter().map(|r| r[c].clone()).collect::<Vec<_>>();
        assert_eq!(
            col(2),
            ["Eins bei 0:10", "Sender 90s", "Folge 3 – Mein Podcast"]
        );
        assert_eq!(col(7), ["Datei", "Radio", "Podcast"]);
        assert_eq!(rows[1][1], "http://127.0.0.1:9/regc-90s-mp3-192");
        // Kontextmenü: „Lesezeichen entfernen …“ verfügbar
        win.forms.ml.select_only(1);
        let items = win.ml_menu_items(&MlMenu::Context);
        let rm = items.iter().find(|i| i.id == "ml.remove").unwrap();
        assert!(rm.enabled);
        assert_eq!(rm.text, "Lesezeichen entfernen …");
        // Entf fragt nach; „Abbrechen“ lässt alles
        win.extra_key(ML_KEY, Some(Key::Delete), None);
        win.popups(&ENV);
        assert!(win.menu.is_some());
        win.menu = None;
        win.run_menu_command("ml.remove.no");
        assert_eq!(win.live.as_ref().unwrap().session.bookmarks.all().len(), 3);
        // bestätigt: der Sender ist weg, die Bibliothek unverändert
        win.extra_key(ML_KEY, Some(Key::Delete), None);
        win.popups(&ENV);
        win.menu = None;
        win.run_menu_command("ml.remove.yes");
        let names: Vec<String> = win
            .live
            .as_ref()
            .unwrap()
            .session
            .bookmarks
            .all()
            .iter()
            .map(|b| b.name.clone())
            .collect();
        assert_eq!(names, ["Eins bei 0:10", "Folge 3 – Mein Podcast"]);
        assert_eq!(lib.read(Library::len), 2);
        assert!(!lib.read(|l| l.is_excluded(&files[0])));
        rerender(win);
        assert_eq!(win.ml().view.rows.len(), 2);
        // auch das Lesezeichen auf eine Datei: nur das Lesezeichen geht
        win.forms.ml.select_only(0);
        win.run_menu_command("ml.remove");
        win.popups(&ENV);
        win.menu = None;
        win.run_menu_command("ml.remove.yes");
        assert_eq!(win.live.as_ref().unwrap().session.bookmarks.all().len(), 1);
        assert!(!lib.read(|l| l.is_excluded(&files[0])));
        assert_eq!(lib.read(Library::len), 2);
    }

    /// Teiler verschieben (Vorschlag, Rückfrage 222); Lage in der Sitzung und beim nächsten
    /// Start wieder da.
    #[test]
    fn splitter_moves_and_is_saved() {
        let mut fx = fixture("split", &[]);
        let win = &mut fx.win;
        let tree = win.ml_form().unwrap().library_rect(false).unwrap();
        assert_eq!(tree.w, testskin::ML_TREE_W);
        let x = tree.right() + testskin::ML_SPLITTER / 2;
        let y = tree.y + 50;
        win.extra_pointer(ML_KEY, PointerEvent::Pressed(x, y, PointerButton::Left));
        win.extra_pointer(ML_KEY, PointerEvent::Moved(x + 30, y));
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Released(x + 30, y, PointerButton::Left),
        );
        rerender(win);
        let tree = win.ml_form().unwrap().library_rect(false).unwrap();
        assert_eq!(tree.w, testskin::ML_TREE_W + 30);
        let table = win.ml_form().unwrap().library_rect(true).unwrap();
        assert_eq!(table.x, tree.right() + testskin::ML_SPLITTER);
        let l = win.window_layout();
        assert_eq!(l.library_split, Some(testskin::ML_TREE_W + 30));
        // neues Fenster mit der gespeicherten Lage
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut w2 = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w2.restore_layout(&l);
        assert!(w2.library_open());
        w2.update();
        assert!(w2.render_extra(ML_KEY, testskin::ML_SIZE).is_some());
        let tree = w2.ml_form().unwrap().library_rect(false).unwrap();
        assert_eq!(tree.w, testskin::ML_TREE_W + 30);
    }

    /// Zeilen zeigen die Zellen der Spalten nach §3.2 (hier „#“ und „File Name“ sichtbar),
    /// der Baum die Gruppen; die Zeilenfarben bleiben.
    #[test]
    fn rows_show_cells() {
        let mut fx = fixture("cells", &[("River Band", "Flow", "Delta")]);
        let win = &mut fx.win;
        win.run_menu_command("ml.group:1");
        win.update();
        let s = win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
        let dump = win.ml_form().unwrap().dump_rects();
        for t in ["„1“", "„00 Delta.wav“", "„File Name“", "„River Band“"] {
            assert!(dump.contains(t), "{t} fehlt:\n{dump}");
        }
        assert_eq!(
            win.ml().view.rows[0],
            [
                "1",
                "00 Delta.wav",
                "Delta",
                "Flow",
                "River Band",
                // Genre aus der Testbibliothek (W-7)
                "G1",
                "",
                "",
                "1:00",
                "",
                "",
                ""
            ]
        );
        // Text weiß auf den Zeilenfarben
        let table = win.ml_form().unwrap().library_rect(true).unwrap();
        let white = (table.y..table.y + 40)
            .flat_map(|y| (table.x..table.right()).map(move |x| (x, y)))
            .filter(|&(x, y)| s.pixel(x, y).unwrap()[..3].iter().all(|&c| c > 200))
            .count();
        assert!(white > 50, "{white}");
    }

    #[test]
    fn texts() {
        assert_eq!(duration_text(0), "0:00");
        assert_eq!(duration_text(185_000), "3:05");
        assert_eq!(duration_text(3_725_000), "1:02:05");
        assert_eq!(date_text_at(0, 0), "1970-01-01 00:00");
        // 2026-12-22 13:45 UTC; Antwort 549: Ortszeit (MEZ +1 h, über Mitternacht)
        assert_eq!(date_text_at(1_797_947_100, 0), "2026-12-22 13:45");
        assert_eq!(date_text_at(1_797_947_100, 3600), "2026-12-22 14:45");
        assert_eq!(date_text_at(1_797_947_100, 11 * 3600), "2026-12-23 00:45");
        assert_eq!(date_text_at(1_797_947_100, -14 * 3600), "2026-12-21 23:45");
        let t = 1_797_947_100;
        assert_eq!(date_text(t), date_text_at(t, local_offset(t)));
        // der Bereichsfilter vergleicht das angezeigte (Orts-)Datum
        assert_eq!(
            range_value(11, &date_text_at(t, 11 * 3600)),
            Some(20_261_223)
        );
        assert_eq!(range_value(11, &date_text_at(t, 0)), Some(20_261_222));
        assert_eq!(stars_text(0), "");
        assert_eq!(stars_text(3), "★★★☆☆");
    }

    /// Zeilenhöhe (Bereich eines Treffers) und Abstand der ersten beiden Zeilen (`b` folgt
    /// auf `a`); gesucht nur in der passenden Liste und nur bis zum Anfang von `b` (F5b).
    fn row_geometry(f: &jam_skin_engine::Form, a: LibraryHit, b: LibraryHit) -> (i32, i32) {
        let r = f.library_rect(in_table(a)).unwrap();
        let mut ya: Vec<i32> = Vec::new();
        for y in r.y..r.bottom() {
            let hit = f.library_hit(r.x + 20, y);
            if hit == Some(a) {
                ya.push(y);
            } else if hit == Some(b) && !ya.is_empty() {
                return (ya.len() as i32, y - ya[0]);
            }
        }
        (ya.len() as i32, 0)
    }

    /// X6 (`skin-list-controls.md` §3.10): Bibliothek mit Inhalt, „Keine Gruppierung“: linke
    /// Liste „(alle anzeigen)“ (gewählt) und je Musikordner ein Eintrag mit Filter; Index „*“
    /// plus Anfangsbuchstaben; Tabelle nach Dateipfad, „#“ = Titelnummer; Zeilenhöhe ohne
    /// `RowContentOffsets` = Zeilenhöhe der Schrift + 5, im Ruhezustand wie bisher.
    #[test]
    fn content_without_grouping() {
        let mut fx = fixture(
            "x6",
            &[
                ("Zeta", "B", "Eins"),
                ("Alpha", "A", "Zwei"),
                ("Mitte", "C", "Drei"),
                ("Alpha", "D", "Vier"),
                ("Beta", "E", "Fünf"),
            ],
        );
        // Tabelle: Dateipfad (00 … 04), nicht Interpret/Album
        let titles: Vec<&str> = fx
            .win
            .ml()
            .view
            .rows
            .iter()
            .map(|r| r[2].as_str())
            .collect();
        assert_eq!(titles, ["Eins", "Zwei", "Drei", "Vier", "Fünf"]);
        let nums: Vec<&str> = fx
            .win
            .ml()
            .view
            .rows
            .iter()
            .map(|r| r[0].as_str())
            .collect();
        assert_eq!(nums, ["1", "2", "3", "4", "5"]);
        // X7 (Rückfrage 271): Zelltext ohne `RowContentOffsets` 4 px (Tabelle) bzw. 3 px (Baum)
        // vom linken Rand der Zeile; Tinte = Stift + Vorlauf des ersten Zeichens (0…3 px)
        {
            let f = fx.win.ml_form().unwrap();
            // erste Zeile des Treffers über eine Spalte nahe am linken Rand (Zeilen und Knoten
            // reichen über die ganze Breite), dann darin der linke Rand – statt jedes Pixel der
            // Liste abzufragen (`library_hit` baut die Liste jedes Mal neu auf; F5b: 347 s)
            let left = |want: LibraryHit, table: bool| {
                let r = f.library_rect(table).unwrap();
                let x0 = r.x + 20;
                let y = (r.y..r.bottom())
                    .find(|&y| f.library_hit(x0, y) == Some(want))
                    .unwrap();
                let x = (r.x..=x0)
                    .find(|&x| f.library_hit(x, y) == Some(want))
                    .unwrap();
                (x, y)
            };
            let ink = |t: &str| {
                f.texts_in(jam_render::Rect::new(0, 0, 4000, 4000))
                    .into_iter()
                    .find(|i| i.text == t)
                    .and_then(|i| i.layout.ink())
                    .unwrap_or_else(|| panic!("Text {t}"))
            };
            let (rx, _) = left(LibraryHit::Row(0), true);
            let d = ink("1").x - rx;
            assert!((4..=7).contains(&d), "Tabelle {d}");
            let (tx, _) = left(LibraryHit::TreeNode(0), false);
            let d = ink(tr("ml.show_all")).x - tx;
            assert!((3..=6).contains(&d), "Baum {d}");
        }
        // linke Liste mit Musikordnern (direkt aufgebaut)
        let music = fx.dir.join("m");
        let other = fx.dir.join("anderswo");
        let folders = vec![music.clone(), other.clone()];
        let mut ml = MlState::default();
        fx.lib.read(|l| ml.rebuild(Some(l), &[], &folders));
        let labels: Vec<String> = ml.view.tree.iter().map(|n| n.label.clone()).collect();
        assert_eq!(
            labels,
            [
                tr("ml.show_all").to_string(),
                music.to_string_lossy().into_owned(),
                other.to_string_lossy().into_owned()
            ]
        );
        assert_eq!(ml.view.tree_selected, Some(0), "„(alle anzeigen)“ gewählt");
        assert_eq!(ml.view.rows.len(), 5);
        // F6b (BUG-041): ohne Gruppierung Buchstaben der Interpreten, nicht der Ordnerpfade
        assert_eq!(ml.view.index, ["A", "B", "M", "Z"]);
        assert_eq!(ml.view.index_selected, None);
        // Ordner filtert die Tabelle
        assert!(ml.select_node(Some(2)));
        fx.lib.read(|l| ml.rebuild(Some(l), &[], &folders));
        assert_eq!((ml.view.tree_selected, ml.view.rows.len()), (Some(2), 0));
        assert!(ml.select_node(Some(1)));
        fx.lib.read(|l| ml.rebuild(Some(l), &[], &folders));
        assert_eq!(ml.view.rows.len(), 5);
        // Buchstabe beschränkt ohne Gruppierung die Tabelle (Interpret), die linke Liste bleibt;
        // „*“ hebt auf
        assert!(ml.select_letter(Some(0)));
        fx.lib.read(|l| ml.rebuild(Some(l), &[], &folders));
        assert_eq!(ml.view.index_selected, Some(0));
        assert_eq!(ml.view.tree.len(), 3);
        let titles: Vec<&str> = ml.view.rows.iter().map(|r| r[2].as_str()).collect();
        assert_eq!(titles, ["Zwei", "Vier"]);
        assert!(ml.select_letter(None));
        fx.lib.read(|l| ml.rebuild(Some(l), &[], &folders));
        assert_eq!(ml.view.rows.len(), 5);
        // Index-Buchstaben: erstes Zeichen, das Buchstabe oder Ziffer ist
        assert_eq!(index_letter("/home/x").as_deref(), Some("H"));
        assert_eq!(index_letter("(unbekannt)").as_deref(), Some("U"));
        assert_eq!(index_letter("--"), None);
        // Interpret-Gruppierung: Buchstaben A, B, M, Z; „B“ lässt nur „Beta“
        fx.win.run_menu_command("ml.group:1");
        rerender(&mut fx.win);
        assert_eq!(fx.win.ml().view.index, ["A", "B", "M", "Z"]);
        let f = fx.win.ml_form().unwrap();
        let r = f.library_rect(false).unwrap();
        // Index oben in der Liste (ohne Textur: Zellen rechts neben „*“); Raster mit 3 px
        // Abstand genügt für eine Zelle (jeder Punkt darin gilt)
        let at = (r.y..r.y + 30)
            .step_by(3)
            .flat_map(|y| (r.x..r.right()).step_by(3).map(move |x| (x, y)))
            .find(|&(x, y)| f.library_hit(x, y) == Some(LibraryHit::IndexCell(1)))
            .expect("Zelle „B“");
        click(&mut fx.win, at);
        rerender(&mut fx.win);
        let labels: Vec<&str> = fx
            .win
            .ml()
            .view
            .tree
            .iter()
            .map(|n| n.label.as_str())
            .collect();
        assert_eq!(labels, ["Beta"]);
        assert_eq!(fx.win.ml().view.index_selected, Some(1));
        let at = point_of(fx.win.ml_form().unwrap(), LibraryHit::TreeAll);
        click(&mut fx.win, at);
        rerender(&mut fx.win);
        assert_eq!(fx.win.ml().view.tree.len(), 4);
        // Zeilenhöhe: Schrift (Tahoma −9) + 5, Tabelle und Baum
        let f = fx.win.ml_form().unwrap();
        let style = jam_skin_engine::text::TextStyle {
            family: "Tahoma".into(),
            height: -9,
            color: 0,
            bold: false,
            italic: false,
            underline: false,
            strikeout: false,
            shadow: None,
            halign: jam_skin_engine::text::HAlign::Left,
            valign: jam_skin_engine::text::VAlign::Center,
            bitmaps: true,
            mono_hinting: false,
            embedded_fonts: true,
            smooth: false,
        };
        let h = jam_skin_engine::text::line_height(f.fonts(), &style).unwrap();
        assert_eq!(jam_skin_engine::ml_line_height(f.fonts(), &style), h);
        // positive Höhe gilt hier als Schriftgröße (Tahoma 13 → wie −13)
        let pos = jam_skin_engine::text::TextStyle {
            height: 13,
            ..style.clone()
        };
        let neg = jam_skin_engine::text::TextStyle {
            height: -13,
            ..style.clone()
        };
        let h13 = jam_skin_engine::text::line_height(f.fonts(), &neg).unwrap();
        assert_eq!(jam_skin_engine::ml_line_height(f.fonts(), &pos), h13);
        assert!(h13 > jam_skin_engine::text::line_height(f.fonts(), &pos).unwrap());
        let (rh, pitch) = row_geometry(f, LibraryHit::Row(0), LibraryHit::Row(1));
        assert_eq!(rh, h + jam_skin_engine::ML_ROW_EXTRA, "Zeilenhöhe Tabelle");
        assert!(pitch == rh || pitch == rh + 1, "{pitch}");
        let (th, tpitch) = row_geometry(f, LibraryHit::TreeNode(0), LibraryHit::TreeNode(1));
        assert_eq!((th, tpitch), (rh, pitch), "Baum wie Tabelle");
    }

    /// F6b (BUG-038): Das Bibliotheksfenster hat Ränder zum Ändern der Größe (Grenzen aus dem
    /// Formular) und merkt Größe und Lage in der Sitzung.
    #[test]
    fn library_window_resizable() {
        use jam_render::dock::{Edge, EdgeHit};
        let mut fx = fixture("f6b-size", &[("A", "B", "C")]);
        let (w, h) = testskin::ML_SIZE;
        let (w, h) = (w as i32, h as i32);
        assert_eq!(
            fx.win.edge_hit_at(Some(ML_KEY), w - 1, h - 1),
            Some(EdgeHit::Resize(Edge::SouthEast))
        );
        assert_eq!(
            fx.win.edge_hit_at(Some(ML_KEY), w - 1, h / 2),
            Some(EdgeHit::Resize(Edge::East))
        );
        assert_eq!(fx.win.edge_hit_at(Some(ML_KEY), w / 2, h / 2), None);
        // Größe frei (400×300, 1200×900), nicht unter der Mindestgröße des Formulars
        let spec = fx.win.ml_spec((0, 0, 1920, 1080)).unwrap();
        assert!(spec.max_size.0.is_none_or(|m| m >= 1200), "{spec:?}");
        assert!(spec.max_size.1.is_none_or(|m| m >= 900), "{spec:?}");
        assert!(spec.min_size.0 <= 400 && spec.min_size.1 <= 300, "{spec:?}");
        for size in [(400, 300), (1200, 900)] {
            assert!(fx.win.render_extra(ML_KEY, size).is_some());
            let spec = fx.win.ml_spec((0, 0, 1920, 1080)).unwrap();
            assert_eq!(spec.size, size);
        }
        // Lage und Größe gehen in die Fensterlagen der Sitzung
        fx.win.extra_moved(ML_KEY, (123, 45));
        let spec = fx.win.ml_spec((0, 0, 1920, 1080)).unwrap();
        assert_eq!((spec.pos, spec.size), (Some((123, 45)), (1200, 900)));
        // andere weitere Fenster erben keine Ränder des Equalizers
        assert_eq!(fx.win.edge_hit_at(Some(9999), 0, 0), None);
    }

    /// Bibliothek aus `n` Titeln (ohne Dateien; Interpreten „A…Z“ mit Nummer, je 7 Titel ein
    /// Album) für Messungen und den Index (F6b, BUG-041/042).
    fn fixture_many(tag: &str, n: usize) -> Fixture {
        let mut fx = fixture(tag, &[]);
        fx.lib.write(|l| {
            for k in 0..n {
                let letter = char::from(b'A' + (k % 26) as u8);
                l.apply_scanned(
                    Scanned {
                        path: fx.dir.join("m").join(format!("{k:05}.wav")),
                        size: 1000 + k as u64,
                        mtime_ns: 1,
                        fingerprint: k as u64,
                        format: Some("WAV".into()),
                        duration_ms: Some(60_000),
                        tags: jam_library::model::Tags {
                            title: format!("Titel {k}"),
                            artist: format!("{letter}-Interpret {}", k % 97).as_str().into(),
                            album: format!("Album {}", k / 7).as_str().into(),
                            track: Some((k % 7) as u32 + 1),
                            ..Default::default()
                        },
                        cover: Default::default(),
                        rating: 0,
                    },
                    1,
                );
            }
        });
        // Neuaufbau während des Einlesens höchstens alle `REBUILD_EVERY`
        std::thread::sleep(REBUILD_EVERY + Duration::from_millis(50));
        fx.win.update();
        assert_eq!(fx.win.ml().view.rows.len(), n);
        fx
    }

    /// Messung (F6b, BUG-042; nur von Hand: `cargo test -p jamplayer --release -- --ignored
    /// library_frame_times --nocapture`): Zeit je `update`, Bild der Bibliothek, Bild des
    /// Hauptfensters und Mausbewegung über der Tabelle, mit 500 bzw. 10 000 Titeln.
    #[test]
    #[ignore]
    fn library_frame_times() {
        for n in [500usize, 10_000] {
            let mut fx = fixture_many(&format!("perf{n}"), n);
            let (w, h) = testskin::ML_SIZE;
            let reps = 50u32;
            let t = Instant::now();
            for _ in 0..reps {
                fx.win.update();
            }
            let update = t.elapsed() / reps;
            let t = Instant::now();
            for _ in 0..reps {
                fx.win.render_extra(ML_KEY, (w, h));
            }
            let ml = t.elapsed() / reps;
            let t = Instant::now();
            for _ in 0..reps {
                fx.win.update();
                fx.win.render((300, 300));
            }
            let main = t.elapsed() / reps;
            let t = Instant::now();
            for k in 0..reps {
                let x = 150 + (k % 40) as i32;
                fx.win.extra_pointer(ML_KEY, PointerEvent::Moved(x, 100));
            }
            let mv = t.elapsed() / reps;
            // Wiedergabe: neue Position je Takt (Zustand übernehmen, Bibliothek zeichnen, wenn
            // sie dabei ungültig wurde)
            let g0 = fx.win.forms.library.as_ref().unwrap().generation;
            let t = Instant::now();
            for k in 0..reps {
                let mut st = fx.win.state.clone();
                st.position_ms = u64::from(k) * 40;
                let g = fx.win.forms.library.as_ref().unwrap().generation;
                fx.win.set_state(st);
                if fx.win.forms.library.as_ref().unwrap().generation != g {
                    fx.win.render_extra(ML_KEY, (w, h));
                }
            }
            let tick = t.elapsed() / reps;
            let redraws = fx.win.forms.library.as_ref().unwrap().generation - g0;
            eprintln!(
                "Messung {n} Titel: update {update:?}, Bild Bibliothek {ml:?}, \
                 update+Bild Hauptfenster {main:?}, Mausbewegung {mv:?}, \
                 Takt mit neuer Position {tick:?} ({redraws} von {reps} Takten zeichnen \
                 die Bibliothek)"
            );
        }
    }

    /// F6b (BUG-042): Ohne Änderung wird die Tabelle nicht neu aufgebaut und nicht kopiert
    /// (Zeilen geteilt); eine neue Position innerhalb derselben Sekunde zeichnet die Bibliothek
    /// nicht neu, eine neue Sekunde schon. Index aus vielen Interpreten (BUG-041).
    #[test]
    fn library_not_rebuilt_without_change() {
        let mut fx = fixture_many("f6b-calm", 500);
        let rows = fx.win.ml().view.rows.clone();
        fx.win.update();
        fx.win.update();
        assert!(Arc::ptr_eq(&rows, &fx.win.ml().view.rows), "neu aufgebaut");
        let shared = fx.win.state.library.as_ref().unwrap().rows.clone();
        assert!(Arc::ptr_eq(&rows, &shared), "kopiert");
        // 26 Anfangsbuchstaben der Interpreten
        assert_eq!(fx.win.ml().view.index.len(), 26);
        let gen = |w: &FormWindow| w.forms.library.as_ref().unwrap().generation;
        let mut st = fx.win.state.clone();
        st.position_ms = 1_000;
        fx.win.set_state(st.clone());
        let g = gen(&fx.win);
        st.position_ms = 1_400;
        assert!(fx.win.set_state(st.clone()));
        assert_eq!(gen(&fx.win), g, "Bibliothek ohne Grund neu gezeichnet");
        st.position_ms = 2_000;
        assert!(fx.win.set_state(st.clone()));
        assert_eq!(gen(&fx.win), g + 1);
        st.volume = 0.25;
        assert!(fx.win.set_state(st));
        assert_eq!(gen(&fx.win), g + 2);
    }

    /// BUG-090: Spaltenbreite durch Ziehen der Grenze im Kopf: Mauszeiger ↔ an der Grenze,
    /// Breite folgt der Maus, nicht unter der Mindestbreite; je Ansicht in der Sitzung, auch
    /// wiederhergestellt; Klick in den Kopf sortiert weiterhin.
    #[test]
    fn column_width_by_dragging_divider() {
        use jam_render::window::{CursorHint, WindowContent};
        let mut fx = fixture(
            "bug090",
            &[("A", "X", "Eins"), ("B", "Y", "Zwei"), ("C", "Z", "Drei")],
        );
        let win = &mut fx.win;
        rerender(win);
        let d = header_point(win.ml_form().unwrap(), LibraryHit::HeaderDivider(0));
        assert_eq!(
            win.cursor_hint(Some(ML_KEY), d.0, d.1),
            Some(CursorHint::ColResize)
        );
        let head = header_point(win.ml_form().unwrap(), LibraryHit::Header(0));
        assert_eq!(win.cursor_hint(Some(ML_KEY), head.0, head.1), None);
        let w0 = jam_skin_engine::column_width(Some(&win.ml().view), 0);
        // um 40 nach rechts ziehen
        win.extra_pointer(ML_KEY, PointerEvent::Pressed(d.0, d.1, PointerButton::Left));
        win.extra_pointer(ML_KEY, PointerEvent::Moved(d.0 + 40, d.1 + 30));
        assert_eq!(
            win.cursor_hint(Some(ML_KEY), d.0 + 40, d.1 + 30),
            Some(CursorHint::ColResize),
            "↔ auch beim Ziehen neben der Grenze"
        );
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Released(d.0 + 40, d.1 + 30, PointerButton::Left),
        );
        assert_eq!(
            jam_skin_engine::column_width(Some(&win.ml().view), 0),
            w0 + 40
        );
        assert_eq!(win.ml().view.sort, None, "Ziehen sortiert nicht");
        rerender(win);
        let d2 = header_point(win.ml_form().unwrap(), LibraryHit::HeaderDivider(0));
        assert_eq!(d2.0, d.0 + 40, "Grenze folgt der Maus");
        // weit nach links: Mindestbreite
        let d = header_point(win.ml_form().unwrap(), LibraryHit::HeaderDivider(0));
        win.extra_pointer(ML_KEY, PointerEvent::Pressed(d.0, d.1, PointerButton::Left));
        win.extra_pointer(ML_KEY, PointerEvent::Moved(d.0 - 500, d.1));
        win.extra_pointer(
            ML_KEY,
            PointerEvent::Released(d.0 - 500, d.1, PointerButton::Left),
        );
        let min = jam_skin_engine::ML_COLUMN_MIN_WIDTH;
        assert_eq!(jam_skin_engine::column_width(Some(&win.ml().view), 0), min);
        // Sitzung je Ansicht; andere Gruppierung mit Vorgabebreite
        let l = win.window_layout();
        assert_eq!(l.library_columns["0:0"].widths[&0], min);
        win.run_menu_command("ml.group:1");
        rerender(win);
        assert_eq!(jam_skin_engine::column_width(Some(&win.ml().view), 0), w0);
        win.run_menu_command("ml.group:0");
        rerender(win);
        assert_eq!(jam_skin_engine::column_width(Some(&win.ml().view), 0), min);
        // Wiederherstellen
        win.forms.ml.widths.clear();
        win.forms.restore(&l);
        rerender(win);
        assert_eq!(jam_skin_engine::column_width(Some(&win.ml().view), 0), min);
        // Kopf sortiert weiterhin
        let head = header_point(win.ml_form().unwrap(), LibraryHit::Header(1));
        click(win, head);
        assert_eq!(win.ml().view.sort, Some((1, false)));
    }

    /// BUG-097 (`theme-jamdark.md` §5.3 v0.4): In JAM Dark sind die Bildlaufleisten der
    /// Bibliothek sichtbar – Tabelle und Baum haben eine Leiste, deren Schieber sich deutlich
    /// von Spur und Liste abhebt (vorher Schieber `#303036` auf Spur `#222226`: unsichtbar).
    #[test]
    fn jamdark_library_scrollbars_visible() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let out = std::env::temp_dir().join(format!("jam-bug097-{}.jamps", std::process::id()));
        jam_tools::theme::build_to(&dir, &out).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        let tracks: Vec<(String, String, String)> = (0..80)
            .map(|k| {
                (
                    format!("Interpret {k:02}"),
                    format!("Album {k}"),
                    format!("Titel {k}"),
                )
            })
            .collect();
        let tracks: Vec<(&str, &str, &str)> = tracks
            .iter()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .collect();
        let mut fx = fixture_skin("bug097", &tracks, &bytes, true);
        let win = &mut fx.win;
        win.run_menu_command("ml.group:1");
        win.update();
        assert!(win.extra_windows(&ENV).iter().any(|s| s.key == ML_KEY));
        let s = win.render_extra(ML_KEY, (800, 500)).unwrap();
        let m = win.ml_host().unwrap().library_metrics();
        let lum = |c: Option<[u8; 4]>| {
            let c = c.unwrap();
            (u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])) as i32 / 3
        };
        for (what, bar) in [("Tabelle", m.vbar), ("Baum", m.tree_vbar)] {
            let v = bar.unwrap_or_else(|| panic!("{what}: senkrechte Leiste"));
            let thumb = lum(s.pixel(v.thumb.x + v.thumb.w / 2, v.thumb.y + v.thumb.h / 2));
            let ty = if v.thumb.bottom() + 4 < v.track.bottom() {
                v.track.bottom() - 2
            } else {
                v.track.y + 1
            };
            let track = lum(s.pixel(v.track.x + v.track.w / 2, ty));
            let list = lum(s.pixel(v.bar.x - 6, v.bar.y + v.bar.h / 2));
            assert!(
                (thumb - track).abs() >= 60 && (thumb - list).abs() >= 60,
                "{what}: Schieber {thumb}, Spur {track}, Liste {list}"
            );
        }
        let _ = std::fs::remove_dir_all(&fx.dir);
    }

    /// BUG-087: Senkrechte Leiste auch am Gruppierungsbaum – im eigenen Fenster und
    /// eingebettet: Klick in die Spur blättert eine Seite, der Schieber zieht bis ans Ende, das
    /// Mausrad über der Leiste rollt den Baum.
    #[test]
    fn tree_scrollbar_own_window_and_embedded() {
        let tracks: Vec<(String, String, String)> = (0..60)
            .map(|k| {
                (
                    format!("Interpret {k:02}"),
                    format!("Album {k}"),
                    format!("Titel {k}"),
                )
            })
            .collect();
        let tracks: Vec<(&str, &str, &str)> = tracks
            .iter()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .collect();
        for embedded in [false, true] {
            let skin = if embedded {
                testskin::acs5_forms_embedded_ml_as("ml")
            } else {
                testskin::acs5_forms()
            };
            let mut fx = fixture_skin(
                if embedded { "bug087-e" } else { "bug087-w" },
                &tracks,
                &skin,
                !embedded,
            );
            let win = &mut fx.win;
            win.run_menu_command("ml.group:1");
            win.update();
            assert_eq!(win.ml().view.tree.len(), 60);
            let size = win.initial_size();
            let draw = |win: &mut FormWindow| {
                win.update();
                if embedded {
                    win.render(size).unwrap();
                } else {
                    win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
                }
            };
            let send = |win: &mut FormWindow, ev: PointerEvent| {
                if embedded {
                    win.pointer(ev);
                } else {
                    win.extra_pointer(ML_KEY, ev);
                }
            };
            draw(win);
            let metrics = |w: &FormWindow| w.ml_host().unwrap().library_metrics();
            let m = metrics(win);
            let v = m.tree_vbar.expect("senkrechte Leiste am Baum");
            let page = m.tree_rows;
            assert!(page > 0 && v.max as usize == 60 - page, "{v:?} {page}");
            let tree = win.ml_host().unwrap().library_rect(false).unwrap();
            assert!(
                tree.contains(v.bar.x, v.bar.y)
                    && (tree.right() - 2..=tree.right()).contains(&v.bar.right()),
                "rechts im Baum: {v:?} {tree:?}"
            );
            // Spur unter dem Schieber: eine Seite
            let at = (v.track.x + 1, v.track.bottom() - 1);
            send(win, PointerEvent::Pressed(at.0, at.1, PointerButton::Left));
            send(win, PointerEvent::Released(at.0, at.1, PointerButton::Left));
            assert_eq!(win.ml().view.tree_scroll, page, "eingebettet: {embedded}");
            assert_eq!(win.ml().view.tree_selected, None, "kein Knoten gewählt");
            draw(win);
            // Schieber bis ans Ende ziehen
            let v = metrics(win).tree_vbar.unwrap();
            let (x, y) = (v.thumb.x + 1, v.thumb.y + 1);
            send(win, PointerEvent::Pressed(x, y, PointerButton::Left));
            send(win, PointerEvent::Moved(x, v.track.bottom() + 50));
            send(
                win,
                PointerEvent::Released(x, v.track.bottom() + 50, PointerButton::Left),
            );
            assert_eq!(win.ml().view.tree_scroll, 60 - page);
            draw(win);
            // Mausrad über der Leiste: zurück
            let v = metrics(win).tree_vbar.unwrap();
            send(win, PointerEvent::Wheel(v.track.x + 1, v.track.y + 5, 2.0));
            assert!(win.ml().view.tree_scroll < 60 - page);
        }
    }

    /// F6b (BUG-040): Eingebaute Bildlaufleisten der Tabelle: Klick in die Spur blättert eine
    /// Seite, Ziehen des Schiebers bis ans Ende, Mausrad über der waagerechten Leiste
    /// waagerecht.
    #[test]
    fn table_scrollbars_click_drag_wheel() {
        let mut fx = fixture_many("f6b-bars", 500);
        let metrics = |w: &FormWindow| w.forms.library.as_ref().unwrap().form.library_metrics();
        let m = metrics(&fx.win);
        let v = m.vbar.expect("senkrechte Leiste");
        let page = m.table_rows;
        assert!(page > 0 && v.max as usize == 500 - page);
        // Klick unter den Schieber: eine Seite
        click(&mut fx.win, (v.track.x + 1, v.track.bottom() - 1));
        assert_eq!(fx.win.ml().view.scroll, page);
        rerender(&mut fx.win);
        // Schieber bis ans Ende ziehen
        let v = metrics(&fx.win).vbar.unwrap();
        let (x, y) = (v.thumb.x + 1, v.thumb.y + 1);
        fx.win
            .extra_pointer(ML_KEY, PointerEvent::Pressed(x, y, PointerButton::Left));
        fx.win
            .extra_pointer(ML_KEY, PointerEvent::Moved(x, v.track.bottom() + 50));
        fx.win.extra_pointer(
            ML_KEY,
            PointerEvent::Released(x, v.track.bottom() + 50, PointerButton::Left),
        );
        assert_eq!(fx.win.ml().view.scroll, 500 - page);
        rerender(&mut fx.win);
        // waagerecht: Klick rechts in die Spur, dann Rad über der Leiste zurück
        let h = metrics(&fx.win).hbar.expect("waagerechte Leiste");
        click(&mut fx.win, (h.track.right() - 1, h.track.y + 1));
        let hs = fx.win.ml().view.hscroll;
        assert!(hs > 0, "{hs}");
        rerender(&mut fx.win);
        fx.win.extra_pointer(
            ML_KEY,
            PointerEvent::Wheel(h.track.x + 5, h.track.y + 1, 1.0),
        );
        assert!(fx.win.ml().view.hscroll < hs);
        // senkrecht blieb dabei, wo es war
        assert_eq!(fx.win.ml().view.scroll, 500 - page);
    }

    /// N6: erster Punkt der Tabelle mit dem Treffer `want` (flächig gesucht – Köpfe liegen
    /// nebeneinander).
    fn header_point(f: &jam_skin_engine::Form, want: LibraryHit) -> (i32, i32) {
        let r = f.library_rect(true).expect("Tabelle");
        let pts: Vec<(i32, i32)> = (r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
            .filter(|&(x, y)| f.library_hit(x, y) == Some(want))
            .collect();
        // Mitte der Fläche (Ränder gehören womöglich dem Teiler)
        let n = pts.len().max(1) as i32;
        let cx = pts.iter().map(|p| p.0).sum::<i32>() / n;
        let cy = pts.iter().map(|p| p.1).sum::<i32>() / n;
        assert!(
            f.library_hit(cx, cy) == Some(want),
            "{want:?} nicht gefunden"
        );
        (cx, cy)
    }

    /// N6: Eintrag `k` des offenen Menüs anklicken (Lage relativ zum Menü).
    fn menu_click(win: &mut FormWindow, k: usize) {
        let (w, (ry, rh)) = {
            let l = &win.menu.as_ref().expect("Menü offen").levels()[0];
            (l.rect.w, l.layout.rows[k])
        };
        let (x, y) = (w / 2, ry + rh / 2);
        win.popup_pointer(0, PointerEvent::Pressed(x, y, PointerButton::Left));
        win.popup_pointer(0, PointerEvent::Released(x, y, PointerButton::Left));
    }

    /// N6: Haken der Einträge des offenen Menüs.
    fn menu_marks(win: &FormWindow) -> Vec<(String, bool)> {
        win.menu.as_ref().unwrap().levels()[0]
            .items
            .iter()
            .filter(|i| i.toggle != Toggle::No)
            .map(|i| (i.text.clone(), i.mark == Mark::Check))
            .collect()
    }

    fn numbers(win: &FormWindow) -> Vec<String> {
        win.ml().view.rows.iter().map(|r| r[0].clone()).collect()
    }

    const TRACKS3: [(&str, &str, &str); 3] = [
        ("Stone", "Rock", "Granite"),
        ("River Band", "Flow", "Delta"),
        ("Alpha", "Air", "Rapids"),
    ];

    /// N6 (`skin-library.md` v0.2 §3a, eigenes Fenster): Kopf sortiert auf → ab → unsortiert,
    /// Filterknopf öffnet das Kästchenmenü ohne zu sortieren, OK filtert (Zähler folgt,
    /// Symbol in der Akzentfarbe), Escape und Abbrechen ändern nichts, „alle“ + OK hebt auf;
    /// der Zustand geht je Ansicht in die Sitzung.
    #[test]
    fn column_headers_sort_and_filter() {
        let mut fx = fixture("n6-headers", &TRACKS3);
        let win = &mut fx.win;
        rerender(win);
        assert_eq!(numbers(win), ["1", "2", "3"]);
        // Sortieren über den Kopf „#“
        let head = header_point(win.ml_form().unwrap(), LibraryHit::Header(0));
        let strip = |win: &mut FormWindow| -> Vec<[u8; 4]> {
            let s = win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
            (head.1 - 3..head.1 + 3)
                .flat_map(|y| (head.0 - 45..head.0 + 50).map(move |x| (x, y)))
                .map(|(x, y)| s.pixel(x, y).unwrap())
                .collect()
        };
        let plain = strip(win);
        click(win, head);
        rerender(win);
        assert_eq!(win.ml().view.sort, Some((0, false)));
        assert_ne!(strip(win), plain, "Sortierpfeil gezeichnet");
        assert_eq!(numbers(win), ["1", "2", "3"]);
        click(win, head);
        rerender(win);
        assert_eq!(win.ml().view.sort, Some((0, true)));
        assert_eq!(numbers(win), ["3", "2", "1"]);
        click(win, head);
        rerender(win);
        assert_eq!(win.ml().view.sort, None);
        assert_eq!(numbers(win), ["1", "2", "3"]);
        // andere Spalte (Dateiname) beginnt aufsteigend, danach ab
        let file = header_point(win.ml_form().unwrap(), LibraryHit::Header(1));
        click(win, file);
        click(win, file);
        rerender(win);
        assert_eq!(win.ml().view.sort, Some((1, true)));
        assert_eq!(numbers(win), ["3", "2", "1"]);
        // Kopf „File Name“ hat keinen Filterknopf
        let f = win.ml_form().unwrap();
        let r = f.library_rect(true).unwrap();
        assert!(!(r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
            .any(|(x, y)| f.library_hit(x, y) == Some(LibraryHit::HeaderFilter(1))));
        // W-7: „#“ ohne Filterknopf; Auswahlliste an „Genre“ (Spalten 0–5 schmal, damit sie
        // im kleinen Fenster sichtbar ist)
        let f = win.ml_form().unwrap();
        assert!(!(r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
            .any(|(x, y)| f.library_hit(x, y) == Some(LibraryHit::HeaderFilter(0))));
        for c in 0..6 {
            win.forms.ml.set_column_width(c, 0);
        }
        rerender(win);
        // Filterknopf „Genre“: Menü, Sortierung bleibt
        let btn = header_point(win.ml_form().unwrap(), LibraryHit::HeaderFilter(5));
        click(win, btn);
        assert_eq!(
            win.ml().view.sort,
            Some((1, true)),
            "Filterknopf sortiert nicht"
        );
        assert_eq!(
            win.forms.ml.menu_request.as_ref().map(|m| &m.0),
            Some(&MlMenu::Filter(5))
        );
        let at = win.forms.ml.menu_request.as_ref().unwrap().1;
        let hb = win.ml_form().unwrap().library_header_bottom().unwrap();
        // BUG-113: links am Spaltenkopf ausgerichtet
        assert_eq!(at.1, hb, "Menü unter dem Kopf");
        assert!(at.0 < btn.0);
        let f = win.ml_form().unwrap();
        assert_eq!(f.library_hit(at.0, btn.1), Some(LibraryHit::Header(5)));
        assert_ne!(f.library_hit(at.0 - 1, btn.1), Some(LibraryHit::Header(5)));
        assert!(hb > btn.1);
        win.popups(&ENV);
        let all = |on: bool| (tr("ml.filter.all").to_owned(), on);
        let v = |s: &str, on: bool| (s.to_owned(), on);
        assert_eq!(
            menu_marks(win),
            [all(true), v("G1", true), v("G2", true), v("G3", true)]
        );
        // „2“ abwählen: Menü bleibt offen, „alle“ folgt
        menu_click(win, 2);
        assert!(win.menu.is_some(), "Kästchen schließt das Menü nicht");
        assert_eq!(
            menu_marks(win),
            [all(false), v("G1", true), v("G2", false), v("G3", true)]
        );
        // OK (nach der Trennlinie)
        menu_click(win, 5);
        assert!(win.menu.is_none());
        rerender(win);
        assert_eq!(numbers(win), ["3", "1"]);
        assert_eq!(win.ml().view.filtered, [5]);
        assert!(info(win).starts_with("2 / "), "{}", info(win));
        // Filtersymbol in der Akzentfarbe (Einzelbild 1)
        let s = win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
        let btn_on = (btn.1 - 4..btn.1 + 4)
            .flat_map(|y| (btn.0 - 4..btn.0 + 4).map(move |x| (x, y)))
            .any(|(x, y)| s.pixel(x, y).unwrap() == testskin::ML_FILTER_ON);
        assert!(btn_on, "Filterknopf in der Akzentfarbe");
        // erneut öffnen: Zustand wie gefiltert; Escape ändert nichts
        click(win, btn);
        win.popups(&ENV);
        assert_eq!(
            menu_marks(win),
            [all(false), v("G1", true), v("G2", false), v("G3", true)]
        );
        menu_click(win, 1);
        win.key(Key::Escape);
        assert!(win.menu.is_none());
        rerender(win);
        assert_eq!(numbers(win), ["3", "1"]);
        // Abbrechen ändert nichts
        click(win, btn);
        win.popups(&ENV);
        menu_click(win, 3);
        menu_click(win, 6);
        assert!(win.menu.is_none());
        rerender(win);
        assert_eq!(numbers(win), ["3", "1"]);
        // Sitzung: je Ansicht (Quelle 0, Gruppierung 0)
        let l = win.window_layout();
        let c = &l.library_columns["0:0"];
        assert_eq!(c.sort, Some((1, true)));
        assert_eq!(c.hidden[&5], ["G2"]);
        // andere Gruppierung: eigener Zustand (unsortiert, ungefiltert)
        win.run_menu_command("ml.group:1");
        rerender(win);
        assert_eq!(win.ml().view.sort, None);
        assert!(win.ml().view.filtered.is_empty());
        win.run_menu_command("ml.group:0");
        rerender(win);
        assert_eq!(numbers(win), ["3", "1"]);
        // „alle“ + OK hebt den Filter auf
        click(win, btn);
        win.popups(&ENV);
        menu_click(win, 0);
        assert_eq!(
            menu_marks(win),
            [all(true), v("G1", true), v("G2", true), v("G3", true)]
        );
        menu_click(win, 5);
        rerender(win);
        assert_eq!(numbers(win), ["3", "2", "1"]);
        assert!(win.ml().view.filtered.is_empty());
        // Wiederherstellen aus der Sitzung
        let mut l = win.window_layout();
        l.library_columns.get_mut("0:0").unwrap().hidden =
            [(5, vec!["G1".to_owned()])].into_iter().collect();
        win.forms.ml.columns.clear();
        win.forms.restore(&l);
        rerender(win);
        assert_eq!(numbers(win), ["3", "2"]);
        assert_eq!(win.ml().view.sort, Some((1, true)));
    }

    /// BUG-113 (`skin-library.md` v0.4 §3c): Die Filter sind Aufklappfelder (Menüfenster)
    /// unter dem Spaltenkopf. Sie schließen bei erneutem Klick auf den Filterknopf, bei Klick
    /// in dieselbe Tabelle oder ein anderes Fenster, bei Esc, beim Verschieben und bei
    /// Größenänderung, und wenn der Compositor die Popups schließt (Wayland: Klick außerhalb);
    /// Schließen ohne OK verwirft die Änderung. Tasten aus jedem Fenster gehen in das Feld,
    /// Klicks im Feld an seine Einträge. Gilt für Text-, Bereichsfilter und Auswahlliste.
    #[test]
    fn filter_dropdowns_close_like_menus() {
        let mut fx = fixture("bug113", &TRACKS3);
        let win = &mut fx.win;
        win.forms.ml.invalidate();
        rerender(win);
        for c in 0..4 {
            win.forms.ml.set_column_width(c, 0);
        }
        rerender(win);
        let btn = |win: &FormWindow, c: usize| {
            header_point(win.ml_form().unwrap(), LibraryHit::HeaderFilter(c))
        };
        let open = |win: &mut FormWindow| {
            let b = btn(win, 3);
            click(win, b);
            assert!(win.forms.ml.filter_pane.is_some(), "Aufklappfeld offen");
            assert_eq!(win.popups(&ENV).len(), 1);
        };
        // erneuter Klick auf den Filterknopf schließt (und öffnet nicht wieder)
        open(win);
        let b = btn(win, 3);
        click(win, b);
        assert!(win.forms.ml.filter_pane.is_none());
        assert!(win.popups(&ENV).is_empty());
        // Tasten aus dem Hauptfenster bzw. der Bibliothek, Klick im Feld; Esc verwirft
        open(win);
        win.text_key(None, Some("r"));
        win.extra_key(ML_KEY, None, Some("o"));
        assert_eq!(
            win.forms
                .ml
                .filter_pane
                .as_ref()
                .unwrap()
                .suggestion_texts(),
            ["Rock"]
        );
        let all = win.forms.ml.filter_pane.as_ref().unwrap().fixed_rows()[1].1;
        win.popup_pointer(
            0,
            PointerEvent::Pressed(all.x + 5, all.y + 5, PointerButton::Left),
        );
        assert!(win.forms.ml.filter_pane.as_ref().unwrap().text.empty);
        win.text_key(Some(Key::Escape), None);
        assert!(win.forms.ml.filter_pane.is_none());
        assert!(win.ml().column_state().text.is_empty(), "verworfen");
        // Klick in dieselbe Tabelle: schließt ohne weitere Wirkung
        open(win);
        let sel = win.ml().view.selected.clone();
        let r = win.ml_form().unwrap().library_rect(true).unwrap();
        click(win, (r.x + r.w / 2, r.bottom() - 4));
        assert!(win.forms.ml.filter_pane.is_none());
        assert_eq!(win.ml().view.selected, sel);
        // Klick ins Hauptfenster
        open(win);
        win.pointer(PointerEvent::Pressed(5, 5, PointerButton::Left));
        assert!(win.forms.ml.filter_pane.is_none());
        // Compositor schließt die Popups (Wayland)
        open(win);
        win.popups_dismissed();
        assert!(win.forms.ml.filter_pane.is_none());
        // Verschieben und Größenänderung des Bibliotheksfensters
        open(win);
        win.extra_moved(ML_KEY, (300, 200));
        assert!(win.forms.ml.filter_pane.is_none());
        open(win);
        let (w, h) = testskin::ML_SIZE;
        win.render_extra(ML_KEY, (w + 20, h));
        assert!(win.forms.ml.filter_pane.is_none());
        win.render_extra(ML_KEY, testskin::ML_SIZE);
        // Bereichsfilter „Jahr“ (Spalte in der Testansicht verborgen) ebenso als Aufklappfeld
        let hb = win.ml_form().unwrap().library_header_bottom().unwrap();
        assert!(win.ml_filter_open_at(6, (10, hb)));
        let specs = win.popups(&ENV);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].size, crate::filterwin::YEAR_SIZE);
        assert_eq!(specs[0].anchor.rect, (10, hb, 0, 0));
        let b = btn(win, 3);
        click(win, b);
        assert!(win.forms.ml.filter_pane.is_none());
        // Auswahlliste („Genre“): Menü unter dem Kopf, erneuter Klick schließt
        for c in 3..6 {
            win.forms.ml.set_column_width(c, 0);
        }
        rerender(win);
        let b = btn(win, 5);
        click(win, b);
        win.popups(&ENV);
        assert!(win.menu.is_some(), "Auswahlliste offen");
        click(win, b);
        assert!(win.menu.is_none());
        win.popups(&ENV);
        assert!(win.menu.is_none(), "nicht wieder geöffnet");
    }

    /// W-7 (`skin-library.md` v0.3 §3c): Filterknopf von „Album“ öffnet den Textfilter
    /// (kein Menü); Vorschlag übernehmen + OK filtert, ODER innerhalb der Spalte, UND mit dem
    /// Bereichsfilter „Jahr“; Symbol in der Akzentfarbe; der Zustand geht je Ansicht in die
    /// Sitzung und kommt von dort zurück.
    #[test]
    fn text_and_range_filters() {
        let mut fx = fixture("w7-filters", &TRACKS3);
        let win = &mut fx.win;
        // Jahre nachtragen: 1990, 2005, 2020
        for (k, p) in fx.files.iter().enumerate() {
            let (artist, album, title) = TRACKS3[k];
            let year = ["1990", "2005", "2020"][k];
            fx.lib.write(|l| {
                l.apply_scanned(
                    Scanned {
                        path: p.clone(),
                        size: 1000 + k as u64,
                        mtime_ns: 2,
                        fingerprint: k as u64,
                        format: Some("WAV".into()),
                        duration_ms: Some(60_000),
                        tags: jam_library::model::Tags {
                            title: title.into(),
                            artist: artist.into(),
                            album: album.into(),
                            year: year.into(),
                            genre: format!("G{}", k + 1).into(),
                            track: Some(k as u32 + 1),
                            ..Default::default()
                        },
                        cover: Default::default(),
                        rating: 0,
                    },
                    2,
                )
            });
        }
        win.forms.ml.invalidate();
        rerender(win);
        for c in 0..4 {
            win.forms.ml.set_column_width(c, 0);
        }
        rerender(win);
        let btn = header_point(win.ml_form().unwrap(), LibraryHit::HeaderFilter(3));
        click(win, btn);
        assert!(win.forms.ml.menu_request.is_none(), "kein Kästchenmenü");
        // BUG-113: Aufklappfeld als Menüfenster unter dem Kopf, links am Kopf ausgerichtet
        assert!(win.wants_text());
        assert!(!win.extra_windows(&ENV).iter().any(|s| s.key == 19));
        let specs = win.popups(&ENV);
        assert_eq!(specs.len(), 1, "ein Aufklappfeld, kein zweites Fenster");
        let spec = specs[0];
        assert_eq!(spec.size, crate::filterwin::TEXT_SIZE);
        assert_eq!(spec.anchor.parent, Some(ML_KEY));
        let below = win.ml_form().unwrap().library_header_bottom().unwrap();
        assert_eq!(spec.anchor.rect.1, below);
        let left = spec.anchor.rect.0;
        assert!(left <= btn.0);
        assert_eq!(
            win.ml_form().unwrap().library_hit(left, btn.1),
            Some(LibraryHit::Header(3))
        );
        assert_ne!(
            win.ml_form().unwrap().library_hit(left - 1, btn.1),
            Some(LibraryHit::Header(3))
        );
        // „ro“ → Vorschlag „Rock“ (Flow, Air enthalten es nicht)
        for ch in ["r", "o"] {
            win.extra_key(ML_KEY, None, Some(ch));
        }
        let p = win.forms.ml.filter_pane.as_ref().unwrap();
        assert_eq!(p.suggestion_texts(), ["Rock"]);
        win.extra_key(ML_KEY, Some(Key::Down), None);
        win.extra_key(ML_KEY, Some(Key::Enter), None);
        // „enthält ai“ dazu (Air)
        for ch in ["a", "i"] {
            win.extra_key(ML_KEY, None, Some(ch));
        }
        win.extra_key(ML_KEY, Some(Key::Enter), None);
        assert!(win.render_popup(0).is_some());
        // Eingabe bei leerem Feld = OK
        win.extra_key(ML_KEY, Some(Key::Enter), None);
        assert!(win.forms.ml.filter_pane.is_none());
        rerender(win);
        assert_eq!(numbers(win), ["1", "3"]);
        assert_eq!(win.ml().view.filtered, [3]);
        assert!(info(win).starts_with("2 / "), "{}", info(win));
        let s = win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
        let on = (btn.1 - 4..btn.1 + 4)
            .flat_map(|y| (btn.0 - 4..btn.0 + 4).map(move |x| (x, y)))
            .any(|(x, y)| s.pixel(x, y).unwrap() == testskin::ML_FILTER_ON);
        assert!(on, "Filterknopf in der Akzentfarbe");
        // UND: Jahr ab 2000
        assert!(win.ml_filter_open(6));
        let p = win.forms.ml.filter_pane.as_mut().unwrap();
        assert_eq!(p.kind, crate::filterwin::Kind::Year);
        for ch in ["2", "0", "0", "0"] {
            win.extra_key(ML_KEY, None, Some(ch));
        }
        win.extra_key(ML_KEY, Some(Key::Enter), None);
        rerender(win);
        assert_eq!(numbers(win), ["3"]);
        assert_eq!(win.ml().view.filtered, [3, 6]);
        // Escape ändert nichts
        assert!(win.ml_filter_open(3));
        win.extra_key(ML_KEY, Some(Key::Escape), None);
        assert!(win.forms.ml.filter_pane.is_none());
        rerender(win);
        assert_eq!(numbers(win), ["3"]);
        // Sitzung
        let l = win.window_layout();
        let c = &l.library_columns["0:0"];
        assert_eq!(c.text[&3].values, ["Rock"]);
        assert_eq!(c.text[&3].contains, ["ai"]);
        assert_eq!(c.ranges[&6].from, Some(2000));
        win.forms.ml.columns.clear();
        rerender(win);
        assert_eq!(numbers(win), ["1", "2", "3"]);
        win.forms.restore(&l);
        rerender(win);
        assert_eq!(numbers(win), ["3"]);
        // „alle“ im Textfilter + OK hebt ihn auf (Jahr bleibt)
        assert!(win.ml_filter_open(3));
        let p = win.forms.ml.filter_pane.as_mut().unwrap();
        let r = p.activate(crate::filterwin::Target::All);
        win.filter_action(r);
        let r = win
            .forms
            .ml
            .filter_pane
            .as_mut()
            .unwrap()
            .activate(crate::filterwin::Target::Ok);
        win.filter_action(r);
        rerender(win);
        assert_eq!(numbers(win), ["2", "3"]);
        assert_eq!(win.ml().view.filtered, [6]);
        // Spalten ohne Filter: kein Dialog
        assert!(!win.ml_filter_open(0));
        assert!(!win.ml_filter_open(8));
    }

    /// W-7 (§3c, Leistung): 10 000 Titel – Öffnen des Textfilters und jeder Tastendruck
    /// (Vorschläge und Zeichnen mit der Schrift des Skins) bleiben flüssig.
    #[test]
    fn text_filter_fluid_with_10000_titles() {
        let mut fx = fixture("w7-perf", &TRACKS3);
        let dir = fx.dir.join("viele");
        fx.lib.write(|l| {
            for k in 0..10_000u64 {
                l.apply_scanned(
                    Scanned {
                        path: dir.join(format!("{k:05}.mp3")),
                        size: 1000,
                        mtime_ns: 1,
                        fingerprint: 100 + k,
                        format: Some("MP3".into()),
                        duration_ms: Some(1000),
                        tags: jam_library::model::Tags {
                            title: format!("Stück {k:05}"),
                            artist: format!("Interpret {}", k % 300).into(),
                            album: format!("Album {}", k % 900).into(),
                            ..Default::default()
                        },
                        cover: Default::default(),
                        rating: 0,
                    },
                    1,
                );
            }
        });
        let win = &mut fx.win;
        win.forms.ml.invalidate();
        rerender(win);
        assert!(win.ml().view.rows.len() >= 10_000);
        let t = Instant::now();
        assert!(win.ml_filter_open(2));
        let open = t.elapsed();
        let mut worst = Duration::ZERO;
        for ch in "stück 0999".chars() {
            let t = Instant::now();
            win.extra_key(ML_KEY, None, Some(&ch.to_string()));
            assert!(win.render_popup(0).is_some());
            worst = worst.max(t.elapsed());
        }
        let p = win.forms.ml.filter_pane.as_ref().unwrap();
        assert_eq!(p.suggestion_texts().len(), 10);
        // Debug-Build: großzügige Grenzen (Release ein Vielfaches schneller)
        assert!(
            worst < Duration::from_millis(150),
            "langsamste Taste {worst:?}"
        );
        assert!(open < Duration::from_secs(1), "Öffnen {open:?}");
        // Übernehmen filtert die 10 000 Zeilen
        win.extra_key(ML_KEY, Some(Key::Down), None);
        win.extra_key(ML_KEY, Some(Key::Enter), None);
        win.extra_key(ML_KEY, Some(Key::Enter), None);
        rerender(win);
        assert_eq!(win.ml().view.rows.len(), 1);
    }

    /// N6: dasselbe eingebettet (M5-Bauart, Menü am Hauptfenster).
    #[test]
    fn column_headers_embedded() {
        let mut fx = fixture_skin(
            "n6-embedded",
            &TRACKS3,
            &testskin::acs5_forms_embedded_ml(),
            false,
        );
        let win = &mut fx.win;
        win.moved((100, 100));
        let size = win.initial_size();
        win.render(size).unwrap();
        assert!(win.ml_embedded());
        win.update();
        win.render(size).unwrap();
        let press = |win: &mut FormWindow, (x, y): (i32, i32)| {
            win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
            win.pointer(PointerEvent::Released(x, y, PointerButton::Left));
            win.update();
            win.render(size).unwrap();
        };
        let head = header_point(
            win.form.docked_form_named(ML_FORM).unwrap(),
            LibraryHit::Header(0),
        );
        press(win, head);
        press(win, head);
        assert_eq!(win.ml().view.sort, Some((0, true)));
        assert_eq!(numbers(win), ["3", "2", "1"]);
        // W-7: Auswahlliste an „Genre“ (Spalten 0–5 schmal, damit sie sichtbar ist)
        for c in 0..6 {
            win.forms.ml.set_column_width(c, 0);
        }
        win.update();
        win.render(size).unwrap();
        let btn = header_point(
            win.form.docked_form_named(ML_FORM).unwrap(),
            LibraryHit::HeaderFilter(5),
        );
        press(win, btn);
        win.popups(&ENV);
        assert!(win.menu.is_some(), "Filtermenü offen");
        assert_eq!(win.menu_parent, None, "Menü am Hauptfenster");
        assert_eq!(win.ml().view.sort, Some((0, true)));
        menu_click(win, 3);
        menu_click(win, 5);
        win.update();
        assert_eq!(numbers(win), ["2", "1"]);
        assert_eq!(win.ml().view.filtered, [5]);
    }

    /// N7 (BUG-082, echtes M5): Das Bibliotheksformular heißt `ml` und ist über eine
    /// `LayoutDockSite` eingedockt; erkannt an `MLTable`/`MLGroupingTree`. Laden, Reiter,
    /// Gruppierung, Baum, Spaltenkopf und Suche wirken dort.
    #[test]
    fn embedded_library_found_by_controls() {
        let mut fx = fixture_skin(
            "n7-ml",
            &[
                ("Stone", "Rock", "Granite"),
                ("River Band", "Flow", "Delta"),
                ("River Band", "Flow", "Rapids"),
            ],
            &testskin::acs5_forms_embedded_ml_as("ml"),
            false,
        );
        let win = &mut fx.win;
        assert!(!win.has_library_window(), "kein Formular MusicLibraryFrame");
        win.moved((100, 100));
        let size = win.initial_size();
        win.render(size).unwrap();
        assert_eq!(win.ml_docked_name(), "ml");
        assert!(win.ml_embedded(), "Bibliothek in „ml“ erkannt");
        win.update();
        assert_eq!(win.ml().view.rows.len(), 3, "Bibliothek geladen");
        win.render(size).unwrap();
        let press = |win: &mut FormWindow, (x, y): (i32, i32)| {
            win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
            win.pointer(PointerEvent::Released(x, y, PointerButton::Left));
            win.update();
            win.render(size).unwrap();
        };
        // Spaltenkopf „#“: absteigend nach zwei Klicks
        let head = header_point(
            win.form.docked_form_named("ml").unwrap(),
            LibraryHit::Header(0),
        );
        press(win, head);
        press(win, head);
        assert_eq!(numbers(win), ["3", "2", "1"]);
        // Gruppierungsknopf öffnet das Menü, Wahl „Interpret“ füllt den Baum
        let site = win.form.docked_form_rect("ml").unwrap();
        let (x, y, w, h) = testskin::ML_GROUP_BTN;
        press(win, (site.x + x + w / 2, site.y + y + h / 2));
        win.popups(&ENV);
        assert!(win.menu.is_some(), "Gruppierungsmenü offen");
        win.key(Key::Escape);
        win.run_menu_command("ml.group:1");
        win.update();
        win.render(size).unwrap();
        let labels: Vec<String> = win.ml().view.tree.iter().map(|n| n.label.clone()).collect();
        assert_eq!(labels, ["River Band", "Stone"]);
        // Baumknoten „River Band“
        let at = point_of(
            win.form.docked_form_named("ml").unwrap(),
            LibraryHit::TreeNode(0),
        );
        press(win, at);
        assert_eq!(win.ml().view.rows.len(), 2);
        // Reiter „Lesezeichen“ und zurück
        let tab = |win: &FormWindow, k: usize| {
            let f = win.form.docked_form_named("ml").unwrap();
            let t = (0..f.nodes().len())
                .flat_map(|i| f.tabs(i))
                .find(|t| t.index == k)
                .expect("Reiter");
            (t.clip.x + 2, t.clip.y + t.clip.h / 2)
        };
        let t1 = tab(win, 1);
        press(win, t1);
        assert_eq!(win.ml().source, 1, "Reiter wirkt");
        let t0 = tab(win, 0);
        press(win, t0);
        assert_eq!(win.ml().source, 0);
        // Suche im eingebetteten Formular
        win.run_menu_command("ml.group:0");
        win.update();
        win.forms.ml.search = crate::textedit::TextEdit::new("granite", false);
        win.ml_search_changed();
        assert_eq!(win.ml().view.rows.len(), 1, "Suche wirkt");
        assert_eq!(
            win.form
                .docked_form_named("ml")
                .unwrap()
                .quick_search_for(jam_skin_engine::SearchTarget::Table)
                .text,
            "granite"
        );
        // BUG-119: die Schnellsuche der Playlist bleibt leer
        assert_eq!(win.form.quick_search().text, "");
        // Menü „Musikbibliothek“ klappt den Bereich „ml“
        win.run_menu_command("library");
        assert_eq!(win.form.docked_shown("ml"), Some(false));
    }

    /// BUG-119 (`skin-library.md` v0.5 §3e): Drei Suchfelder in der eingebetteten Bibliothek
    /// (Tabelle ohne Bindung, `MLGroupingTree.QuickSearch`, `Playlist.QuickSearch`) filtern je
    /// nur ihre Liste: Baum (mit Unterknoten bzw. oberem Eintrag; „(alle anzeigen)“ bleibt),
    /// Tabelle (Statuszeile folgt), Playlist (ohne Treffer der Hinweis). Jedes Feld zeigt nur
    /// seinen Text; `MLSearch.Cancel` (sichtbar nach `MLSearch.Text`) und Esc leeren nur das
    /// eigene Feld.
    #[test]
    fn three_quick_searches_are_separate() {
        use jam_skin_engine::SearchTarget;
        let mut fx = fixture_skin(
            "b119",
            &[
                ("Stone", "Rock", "Granite"),
                ("River Band", "Flow", "Delta"),
                ("River Band", "Flow", "Rapids"),
            ],
            &testskin::acs5_three_searches(),
            false,
        );
        let files = fx.files.clone();
        let win = &mut fx.win;
        win.moved((100, 100));
        let size = win.initial_size();
        win.render(size).unwrap();
        assert!(win.ml_embedded());
        win.dropped(files);
        win.run_menu_command("ml.group:2");
        win.update();
        win.render(size).unwrap();
        let ml = |win: &FormWindow| win.form.docked_form_named("ml").unwrap().clone();
        let centre = |win: &FormWindow, name: &str| {
            let r = ml(win).find(name).unwrap_or_else(|| panic!("{name}")).rect;
            (r.x + r.w / 2, r.y + r.h / 2)
        };
        let press = |win: &mut FormWindow, (x, y): (i32, i32)| {
            win.pointer(PointerEvent::Moved(x, y));
            win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
            win.pointer(PointerEvent::Released(x, y, PointerButton::Left));
            win.update();
            win.render(size).unwrap();
        };
        let type_in = |win: &mut FormWindow, t: &str| {
            win.text_key(None, Some(t));
            win.update();
            win.render(size).unwrap();
        };
        let tree = |win: &FormWindow| -> Vec<String> {
            win.ml().view.tree.iter().map(|n| n.label.clone()).collect()
        };
        let shown = |win: &FormWindow| win.form.first_playlist_shown().unwrap();
        assert_eq!(tree(win), ["River Band", "Flow", "Stone", "Rock"]);
        assert_eq!(win.ml().view.rows.len(), 3);
        assert_eq!(shown(win), (3, false));
        // Baum: „riv“ → River Band mit Flow; Tabelle und Playlist unverändert
        let p = centre(win, "MLTreeSearch");
        press(win, p);
        assert_eq!(win.form.focused_search(), Some(SearchTarget::Tree));
        type_in(win, "riv");
        assert_eq!(tree(win), ["River Band", "Flow"]);
        assert_eq!(win.ml().view.rows.len(), 3, "Tabelle unverändert");
        assert_eq!(shown(win), (3, false), "Playlist unverändert");
        // Unterknoten trifft: „roc“ → Stone mit Rock
        win.ml_search_key(SearchTarget::Tree, Some(Key::Escape), None);
        type_in(win, "roc");
        assert_eq!(tree(win), ["Stone", "Rock"]);
        // Tabelle: „granite“ → eine Zeile, Statuszeile folgt; Baum behält seinen Text
        let p = centre(win, "MLSearch");
        press(win, p);
        assert_eq!(win.form.focused_search(), Some(SearchTarget::Table));
        assert!(
            !ml(win).find("MLSearchX").unwrap().visible,
            "✕ ohne Text verborgen"
        );
        type_in(win, "granite");
        assert_eq!(win.ml().view.rows.len(), 1);
        assert!(info(win).starts_with("1 / "), "{}", info(win));
        assert_eq!(tree(win), ["Stone", "Rock"], "Baum unverändert");
        assert_eq!(shown(win), (3, false), "Playlist unverändert");
        assert!(
            ml(win).find("MLSearchX").unwrap().visible,
            "✕ bei Text sichtbar"
        );
        // Playlist: „zzz“ → keine Treffer, Hinweis; Tabelle und Baum unverändert
        let p = centre(win, "MLPlSearch");
        press(win, p);
        assert_eq!(win.form.focused_search(), Some(SearchTarget::Playlist));
        type_in(win, "zzz");
        assert_eq!(shown(win), (0, true), "Hinweis „No results“");
        assert_eq!(win.ml().view.rows.len(), 1);
        assert_eq!(tree(win), ["Stone", "Rock"]);
        // jedes Feld zeigt seinen Text
        let f = ml(win);
        let text = |n: &str| {
            f.text_of(
                f.nodes()
                    .iter()
                    .position(|x| x.name.as_deref() == Some(n))
                    .unwrap(),
            )
        };
        assert_eq!(text("MLTreeSearch").as_deref(), Some("roc"));
        assert_eq!(text("MLSearch").as_deref(), Some("granite"));
        assert_eq!(text("MLPlSearch").as_deref(), Some("zzz"));
        // Esc leert nur die Playlist-Suche
        win.text_key(Some(Key::Escape), None);
        win.update();
        win.render(size).unwrap();
        assert_eq!(shown(win), (3, false));
        assert_eq!(win.ml().view.rows.len(), 1, "Tabelle behält ihre Suche");
        // ✕ leert nur die Tabellensuche
        let p = centre(win, "MLSearchX");
        press(win, p);
        assert_eq!(win.ml().view.rows.len(), 3, "Tabelle wieder voll");
        assert_eq!(tree(win), ["Stone", "Rock"], "Baum behält seine Suche");
        // ohne Gruppierung: „(alle anzeigen)“ bleibt bei jeder Baumsuche
        win.run_menu_command("ml.group:0");
        win.update();
        win.render(size).unwrap();
        let all = tree(win)[0].clone();
        let p = centre(win, "MLTreeSearch");
        press(win, p);
        win.ml_search_key(SearchTarget::Tree, Some(Key::Escape), None);
        type_in(win, "xyz");
        assert_eq!(tree(win), [all]);
    }

    /// Antwort 555: Im Suchfeld des Baums bewegen ↑/↓ die Baumauswahl (nicht die Tabelle).
    #[test]
    fn tree_search_arrows_move_tree_selection() {
        let mut fx = fixture_skin(
            "b119-keys",
            &[
                ("Stone", "Rock", "Granite"),
                ("River Band", "Flow", "Delta"),
            ],
            &testskin::acs5_three_searches(),
            false,
        );
        let win = &mut fx.win;
        win.moved((100, 100));
        let size = win.initial_size();
        win.render(size).unwrap();
        win.run_menu_command("ml.group:2");
        win.update();
        win.render(size).unwrap();
        let r = win
            .form
            .docked_form_named("ml")
            .unwrap()
            .find("MLTreeSearch")
            .unwrap()
            .rect;
        let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
        win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
        win.pointer(PointerEvent::Released(x, y, PointerButton::Left));
        win.update();
        assert_eq!(
            win.form.focused_search(),
            Some(jam_skin_engine::SearchTarget::Tree)
        );
        let focus_before = win.ml().view.focus;
        win.text_key(Some(Key::Down), None);
        assert_eq!(win.ml().view.tree_selected, Some(0));
        win.text_key(Some(Key::Down), None);
        assert_eq!(win.ml().view.tree_selected, Some(1));
        win.text_key(Some(Key::Up), None);
        assert_eq!(win.ml().view.tree_selected, Some(0));
        assert_eq!(win.ml().view.focus, focus_before, "Tabelle unberührt");
    }

    /// BUG-146: Im Fenster der per Skript abgedockten Bibliothek (Classic) wirken auch die
    /// übrigen Steuerelemente des Formulars, nicht nur Tabelle und Baum: Ziehen am Kopf
    /// verschiebt, der Rand ändert die Größe, der Menüknopf öffnet sein Menü, Tippen ins
    /// `SearchEdit` filtert die Tabelle, Schließen blendet das Fenster nur aus.
    #[test]
    fn script_undocked_library_controls_work() {
        use super::super::undockwin::UNDOCK_KEY0;
        use jam_render::dock::EdgeHit;
        let tracks = [
            ("Ann", "Erste", "One"),
            ("Ann", "Erste", "Two"),
            ("Ben", "Zweite", "Three"),
            ("Ben", "Zweite", "Four"),
            ("Cid", "Dritte", "Five"),
        ];
        let mut fx = fixture_skin(
            "b146",
            &tracks,
            &testskin::acs5_layout_switch_lib_controls(),
            false,
        );
        let w = &mut fx.win;
        w.set_skin(std::path::Path::new("/nirgends/Wechsel.acs5"), None);
        w.moved((300, 200));
        w.extra_windows(&ENV);
        w.render(w.size);
        w.update();
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        let key = super::super::skinforms::key_of(k);
        w.render_extra(key, (120, 40));
        let click = |w: &mut FormWindow, key: u64, (x, y): (i32, i32)| {
            w.extra_pointer(key, PointerEvent::Moved(x, y));
            let a = w.extra_pointer(key, PointerEvent::Pressed(x, y, PointerButton::Left));
            let b = w.extra_pointer(key, PointerEvent::Released(x, y, PointerButton::Left));
            w.update();
            (a, b)
        };
        click(w, key, (2 * 40 + 20, 20));
        let r = w.external();
        w.render(r.resize.unwrap_or(w.size));
        w.update();
        let spec = w
            .extra_windows(&ENV)
            .into_iter()
            .find(|s| s.key == UNDOCK_KEY0)
            .expect("Fenster der Bibliothek");
        assert_eq!(w.ml_window_key(), Some(UNDOCK_KEY0));
        let (ww, wh) = spec.size;
        assert!(w.render_extra(UNDOCK_KEY0, spec.size).is_some());
        assert!(w.ml().view.content_info().starts_with('5'));
        // Ziehen am Kopf (freie Fläche): Fenster verschieben
        let (a, _) = click(w, UNDOCK_KEY0, testskin::LIBC_HEAD_FREE);
        assert!(a.start_drag, "Ziehen am Kopf verschiebt das Fenster");
        // Rand: Größe ändern (rechts unten, gleich innerhalb des durchsichtigen Rands)
        let ins = w.undock_insets(UNDOCK_KEY0);
        let (ex, ey) = (ww as i32 - ins.right - 1, wh as i32 - ins.bottom - 1);
        assert!(
            matches!(
                w.edge_hit_at(Some(UNDOCK_KEY0), ex, ey),
                Some(EdgeHit::Resize(_))
            ),
            "Rand ändert die Größe ({ins:?})"
        );
        // Menüknopf: Menü des Knopfs
        let (mx, my, mw, mh) = testskin::LIBC_MENU;
        click(w, UNDOCK_KEY0, (mx + mw / 2, my + mh / 2));
        assert!(!w.popups(&ENV).is_empty(), "Menüknopf öffnet sein Menü");
        w.popups_dismissed();
        w.menu = None;
        // Suchfeld: Klick gibt den Fokus, Tippen filtert
        let (sx, sw, sh) = testskin::LIBC_SEARCH;
        let sy = wh as i32 - 9 - 20 + 2;
        click(w, UNDOCK_KEY0, (sx + sw / 2, sy + sh / 2));
        assert_eq!(
            w.ml_search_focused(),
            Some(SearchTarget::Table),
            "Klick ins Suchfeld gibt ihm den Fokus"
        );
        assert!(w.extra_wants_keys(UNDOCK_KEY0));
        let field = |w: &mut FormWindow| {
            let img = w.render_extra(UNDOCK_KEY0, spec.size).unwrap();
            let mut v = Vec::new();
            for y in sy..sy + sh {
                for x in sx..sx + sw {
                    v.push(img.pixel(x, y));
                }
            }
            v
        };
        let empty = field(w);
        w.extra_key(UNDOCK_KEY0, None, Some("Ben"));
        w.update();
        assert_ne!(field(w), empty, "Text im Suchfeld gezeichnet");
        assert_eq!(w.ml().search.text, "Ben");
        assert!(
            w.ml().view.content_info().starts_with('2'),
            "gefiltert: {}",
            w.ml().view.content_info()
        );
        let f = w.ml_host().unwrap();
        assert_eq!(f.quick_search_for(SearchTarget::Table).text, "Ben");
        // Schließen: nur ausblenden, bleibt abgedockt
        click(
            w,
            UNDOCK_KEY0,
            (ww as i32 - testskin::LIBC_CLOSE_RIGHT + 8, 9 + 10),
        );
        assert_eq!(w.undock_open("Lib"), Some(false), "Schließen blendet aus");
        assert!(w.form.undocked_form("Lib").is_some(), "bleibt abgedockt");
        assert!(!w.library_open(), "nicht das eigene Bibliotheksfenster");
    }

    /// BUG-137 Nachtrag (b): Die per Skript abgedockte Bibliothek (Classic) zeigt im eigenen
    /// Fenster die Titel der Bibliothek (vorher „0 / 00:00:00:00 / 0 B“, leerer Baum) und
    /// lässt sich dort bedienen (Klick wählt eine Zeile).
    #[test]
    fn script_undocked_library_shows_titles() {
        use super::super::undockwin::UNDOCK_KEY0;
        let tracks = [
            ("Ann", "Erste", "One"),
            ("Ann", "Erste", "Two"),
            ("Ben", "Zweite", "Three"),
            ("Ben", "Zweite", "Four"),
            ("Cid", "Dritte", "Five"),
        ];
        let mut fx = fixture_skin("b137", &tracks, &testskin::acs5_layout_switch(), false);
        let w = &mut fx.win;
        w.set_skin(std::path::Path::new("/nirgends/Wechsel.acs5"), None);
        w.moved((300, 200));
        w.extra_windows(&ENV);
        w.render(w.size);
        w.update();
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        let key = super::super::skinforms::key_of(k);
        w.render_extra(key, (120, 40));
        let (x, y) = (2 * 40 + 20, 20);
        w.extra_pointer(key, PointerEvent::Moved(x, y));
        w.extra_pointer(key, PointerEvent::Pressed(x, y, PointerButton::Left));
        w.extra_pointer(key, PointerEvent::Released(x, y, PointerButton::Left));
        w.update();
        let r = w.external();
        w.render(r.resize.unwrap_or(w.size));
        w.update();
        let spec = w
            .extra_windows(&ENV)
            .into_iter()
            .find(|s| s.key == UNDOCK_KEY0)
            .expect("Fenster der Bibliothek");
        assert!(w.ml_visible(), "abgedockte Bibliothek gilt als sichtbar");
        assert_eq!(w.ml_window_key(), Some(UNDOCK_KEY0));
        assert!(w.render_extra(UNDOCK_KEY0, spec.size).is_some());
        let f = w.ml_host().expect("Bibliothek im eigenen Fenster");
        assert!(
            w.ml().view.content_info().starts_with('5'),
            "{}",
            w.ml().view.content_info()
        );
        let (rx, ry) = point_of(f, LibraryHit::Row(1));
        w.extra_pointer(UNDOCK_KEY0, PointerEvent::Moved(rx, ry));
        w.extra_pointer(
            UNDOCK_KEY0,
            PointerEvent::Pressed(rx, ry, PointerButton::Left),
        );
        w.extra_pointer(
            UNDOCK_KEY0,
            PointerEvent::Released(rx, ry, PointerButton::Left),
        );
        w.update();
        assert!(w.render_extra(UNDOCK_KEY0, spec.size).is_some());
        let view = w.ml_view().expect("Ansicht");
        assert!(view.is_selected(1), "Klick wählt Zeile 2");
    }
}
