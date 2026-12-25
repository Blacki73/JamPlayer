//! Inhalt der Musikbibliothek für `MLTable` und `MLGroupingTree` (W2, `skin-library.md` v0.1
//! §2, Vorschlag JamPlayer). Der Player füllt [`LibraryView`] aus seiner Bibliothek; die Engine
//! zeichnet daraus Baumknoten und Tabellenzeilen und meldet Treffer
//! ([`crate::Form::library_hit`]).

use crate::playback::format_size;
use crate::template::TextValue;

/// Ein Knoten des Gruppierungsbaums.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TreeNode {
    /// Beschriftung (z. B. Interpret, „Album (Jahr)“).
    pub label: String,
    /// Tiefe (0 = oberste Ebene); eingerückt um [`TREE_INDENT`] je Ebene.
    pub depth: u8,
}

/// Einrückung je Ebene des Baums in Pixeln [Festlegung JamPlayer, Rückfrage 223].
pub const TREE_INDENT: i32 = 12;

/// Was der Baum, die Tabelle und die Pins der Bibliothek zeigen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryView {
    /// Knoten des Baums unter der Zelle „*“.
    pub tree: Vec<TreeNode>,
    /// Gewählter Knoten; `None` = „*“ (alle).
    pub tree_selected: Option<usize>,
    /// Buchstabenindex über dem Baum nach der Zelle „*“ (X6, §3.10): Anfangsbuchstaben der
    /// Einträge der linken Liste.
    pub index: Vec<String>,
    /// Gewählte Zelle des Index (`None` = „*“).
    pub index_selected: Option<usize>,
    /// Erster sichtbarer Baumknoten (Bildlauf in Zeilen).
    pub tree_scroll: usize,
    /// Zellen je Tabellenzeile in der Spaltenreihenfolge von [`crate::ML_COLUMNS`]. Geteilt
    /// (F6b, BUG-042): der Zustand wird bei jeder Änderung kopiert und verglichen; so kostet
    /// das bei 10 000 Zeilen nichts.
    pub rows: std::sync::Arc<Vec<Vec<String>>>,
    /// Ausgewählte Zeilen (Index in `rows`).
    pub selected: Vec<bool>,
    /// Zeile mit dem Fokus.
    pub focus: Option<usize>,
    /// Erste sichtbare Zeile der Tabelle.
    pub scroll: usize,
    /// Waagerechter Bildlauf der Tabelle in Pixeln.
    pub hscroll: i32,
    /// Datenquellen (`prvMusicLibraryManager.DataSources`) und die aktive.
    pub sources: Vec<String>,
    /// aktive Datenquelle (Index in `sources`)
    pub source: usize,
    /// Name der gewählten Gruppierung (`GroupingPresets`) und ihr Index (`MLTable.GroupMode`).
    pub grouping: String,
    /// siehe `grouping`
    pub group_mode: i64,
    /// N6 (`skin-library.md` v0.2 §3a): Sortierspalte (Index in [`crate::ML_COLUMNS`]) und
    /// absteigend; `None` = unsortiert (Vorgabe der Ansicht).
    pub sort: Option<(usize, bool)>,
    /// N6: Spalten mit wirksamem Filter (Filtersymbol in der Akzentfarbe).
    pub filtered: Vec<usize>,
    /// BUG-090: Spaltenbreiten der Ansicht (Index in [`crate::ML_COLUMNS`]); fehlt eine oder
    /// ist sie 0, gilt die Vorgabe.
    pub widths: Vec<i32>,
    /// Summen der gezeigten Einträge: Dauer (ms) und Größe (Bytes).
    pub total_ms: u64,
    /// siehe `total_ms`
    pub total_size: u64,
}

/// BUG-090: kleinste Spaltenbreite beim Ziehen der Spaltengrenze [Festlegung JamPlayer].
pub const ML_COLUMN_MIN_WIDTH: i32 = 24;

/// BUG-090: Breite der Spalte `c`: aus `view` ([`LibraryView::widths`]), sonst die Vorgabe aus
/// [`crate::ML_COLUMNS`].
pub fn column_width(view: Option<&LibraryView>, c: usize) -> i32 {
    view.and_then(|v| v.widths.get(c).copied())
        .filter(|&w| w > 0)
        .map(|w| w.max(ML_COLUMN_MIN_WIDTH))
        .unwrap_or_else(|| crate::ML_COLUMNS.get(c).map_or(0, |d| d.1))
}

impl LibraryView {
    /// Ist die Zeile ausgewählt?
    pub fn is_selected(&self, k: usize) -> bool {
        self.selected.get(k).copied().unwrap_or(false)
    }

    /// `MLTable.ContentInfo`: Anzahl / Gesamtdauer / Größe (§2, wie `Playlist.ContentInfo`).
    pub fn content_info(&self) -> String {
        format!(
            "{} / {} / {}",
            self.rows.len(),
            TextValue::Time {
                ms: self.total_ms,
                days: true
            }
            .display(),
            format_size(self.total_size)
        )
    }
}

/// Treffer in Baum oder Tabelle der Bibliothek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryHit {
    /// Zelle „*“ des Baums (alle)
    TreeAll,
    /// Buchstabe `k` des Index (X6, nach „*“)
    IndexCell(usize),
    /// Knoten des Baums
    TreeNode(usize),
    /// freie Fläche des Baums
    Tree,
    /// Zeile der Tabelle
    Row(usize),
    /// freie Fläche, Kopf oder Bildlaufleiste der Tabelle
    Table,
    /// N6: Spaltenkopf `k` außerhalb des Filterknopfs (sortiert)
    Header(usize),
    /// N6: Filterknopf im Spaltenkopf `k`
    HeaderFilter(usize),
    /// BUG-090: Grenze rechts von Spalte `k` im Kopf (Breite ziehen)
    HeaderDivider(usize),
}

/// Eingebaute Bildlaufleiste der Tabelle (F6b, BUG-040): ganze Leiste, Spur zwischen den
/// Knöpfen und Schieber (absolut); Werte in Zeilen (senkrecht) bzw. Pixeln (waagerecht).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryBar {
    /// ganze Leiste (mit Knöpfen)
    pub bar: jam_render::Rect,
    /// Spur zwischen den Knöpfen
    pub track: jam_render::Rect,
    /// Schieber
    pub thumb: jam_render::Rect,
    /// größter Bildlauf
    pub max: i32,
    /// Bildlauf jetzt
    pub pos: i32,
    /// Seite (sichtbare Zeilen bzw. Breite)
    pub page: i32,
}

/// Maße von Baum bzw. Tabelle (für Bildlauf und Seitenweise Bewegung).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LibraryMetrics {
    /// Ganz sichtbare Zeilen der Tabelle bzw. des Baums.
    pub table_rows: usize,
    /// siehe `table_rows`
    pub tree_rows: usize,
    /// Größter waagerechter Bildlauf der Tabelle.
    pub max_hscroll: i32,
    /// Eingebaute Bildlaufleisten der Tabelle: waagerecht und senkrecht (F6b, BUG-040).
    pub hbar: Option<LibraryBar>,
    /// siehe `hbar`
    pub vbar: Option<LibraryBar>,
    /// BUG-087: eingebaute senkrechte Leiste des Baums (Werte in Knoten).
    pub tree_vbar: Option<LibraryBar>,
}
