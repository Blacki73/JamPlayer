//! Formular: Objektbaum, Layout (`skin-layout.md` §2/§3) und Zeichnen (§4).

use std::collections::HashMap;
use std::sync::Arc;

use jam_render::{tint_pixels, FillMode, ImageView, Pargb, Rect, Surface, TileAreas, TintMode};
use jam_skin_format::image::{read_image, SkinImage, StretchMode, TileDirection};
use jam_skin_format::xml::{read_any, Element, ImageSet};
use jam_skin_format::{ResourceIndex, ResourceKind, Skin};

use crate::expr::ExprValue;
use crate::props;
use crate::providers::{Binding, ProviderState, SkinProvider, SkinProviders};
use crate::resources::{ColorRef, FontSpec, ResolvedTexture, Resources, TextureRef};
use crate::reststate::{ActionHandler, PinSource};
use crate::template::{self, TextValue};
use crate::text::{
    self, FontDb, HAlign, Localization, ShadowDir, ShadowStyle, TextLayout, TextStyle, VAlign,
};
use crate::EngineError;

mod custom_menu;
pub use custom_menu::CustomMenuEntry;
mod displays;
mod filter_box;
pub use filter_box::FilterBoxColors;
mod input;
mod lists;
mod menu_skin;
mod meter;
mod pinwrite;
mod richtext;
mod runtime;
mod script_config;
mod script_host;
mod scroll;
mod search;
mod shared;
pub use shared::SharedChanges;
mod tabs;
mod visual;
mod wave;

pub use lists::{inactive_states, moved_order, ListKey, Modifiers, DRAG_THRESHOLD};
pub use lists::{
    ml_line_height, playlist_groups, playlist_text_offset, search_matches, state_names, PlMetrics,
    PlRow, PlRowKind, PlaylistUi, FORMAT_MAIN_LINE, FORMAT_SECOND_LINE, GROUP_FORMAT_LINE,
    ML_COLUMNS, ML_ROW_EXTRA,
};

pub use meter::{to_dbfs, MeterProps, LEVEL_METER_CLASS, METER_FALL_DB_PER_S};
pub use scroll::LineMark;
pub use tabs::TabItem;

pub use displays::{
    digit_frame, fit_cells, running_offset, time_text, RUNNING_LINE_TEMPLATE, RUNNING_REST_X,
};
pub use input::{HitTarget, MouseLook, PointerResponse, Tooltip};
pub use menu_skin::{MenuRequest, PopupMenu, EXTRA_MENUS};
pub use script_config::skin_config_path;
pub use script_host::MouseButton;
pub use search::{QuickSearch, SearchTarget};
pub use visual::{
    equalizer_curve, peak_levels, preamp_line, SpectrumFrame, VisualInput, LEVEL_FALL,
};
pub use wave::{flat_wave, wave_shape, VisualMode, WaveShape, VIS_BACKGROUND, VIS_HIGH, VIS_LOW};

/// Art eines Objekts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// Hintergrundobjekt (`item`), angeordnet nach `Alignment`.
    Background,
    /// Steuerelement (`control`), angeordnet nach `PlaceInfo`.
    Control,
}

/// `Alignment` eines Hintergrundobjekts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Alignment {
    /// `laTop` (Vorgabe, `skin-layout.md` §2.1).
    #[default]
    Top,
    /// `laBottom`
    Bottom,
    /// `laLeft`
    Left,
    /// `laRight`
    Right,
    /// `laClient`
    Client,
}

impl Alignment {
    fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let eq = |t: &str| s.eq_ignore_ascii_case(t);
        Some(if eq("laTop") {
            Alignment::Top
        } else if eq("laBottom") {
            Alignment::Bottom
        } else if eq("laLeft") {
            Alignment::Left
        } else if eq("laRight") {
            Alignment::Right
        } else if eq("laClient") {
            Alignment::Client
        } else {
            return None;
        })
    }

    fn group(self) -> u8 {
        match self {
            Alignment::Top => 0,
            Alignment::Bottom => 1,
            Alignment::Left => 2,
            Alignment::Right => 3,
            Alignment::Client => 4,
        }
    }
}

/// `LayoutDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutDirection {
    /// `ldDefault`
    #[default]
    Default,
    /// `ldHorizontal`: Client-Kinder nebeneinander.
    Horizontal,
    /// `ldVertical`: Client-Kinder untereinander.
    Vertical,
}

/// Layout-Eigenschaften eines Hintergrundobjekts (Vorgaben nach `skin-layout.md` §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundProps {
    /// `Alignment`
    pub alignment: Alignment,
    /// `AlignmentLevel`
    pub level: i32,
    /// `AlignmentMargins` (l, o, r, u)
    pub margins: [i32; 4],
    /// `AllowResizeByWidth`
    pub allow_width: bool,
    /// `AllowResizeByHeight`
    pub allow_height: bool,
    /// `AutoSize` in der Breite (`True` oder `csWidth`)
    pub auto_width: bool,
    /// `AutoSize` in der Höhe (`True` oder `csHeight`)
    pub auto_height: bool,
    /// `SizeMinimal` (B, H)
    pub size_min: Option<(i32, i32)>,
    /// `SizeMaximal` (B, H; 0 = unbegrenzt)
    pub size_max: Option<(i32, i32)>,
    /// `LayoutDirection`
    pub direction: LayoutDirection,
    /// `AutoHide`
    pub auto_hide: bool,
    /// `AutoHideParentSizeThreshold`
    pub auto_hide_threshold: i32,
}

impl BackgroundProps {
    /// Darf in der Breite wachsen: `AllowResizeByWidth`, außer `SizeMaximal` nennt dort 0.
    ///
    /// BUG-126 (`skin-layout.md` §2.2 Schritt 3, Antwort des Spec-Teams zu N13): Eine 0 in
    /// `SizeMaximal` heißt in dieser Richtung immer „keine Grenze“, auch wenn `SizeMinimal`
    /// gleich ist; eine 0 in `SizeMinimal` heißt „keine Untergrenze“. Charm `mwNavigation`
    /// (`SizeMinimal` = `SizeMaximal` = 310,0, `AllowResizeBy…` = False) ist damit 310 breit
    /// fest und in der Höhe frei. Ohne `SizeMaximal` hält `AllowResizeBy…` = False weiter die
    /// Wunschgröße (§7.11, Pandemic) [UNBESTÄTIGT, Rückfrage 567].
    pub fn grows_width(&self) -> bool {
        self.allow_width || self.size_max.is_some_and(|m| m.0 == 0)
    }

    /// Wie [`BackgroundProps::grows_width`] für die Höhe.
    pub fn grows_height(&self) -> bool {
        self.allow_height || self.size_max.is_some_and(|m| m.1 == 0)
    }
}

/// `PlaceInfo` eines Steuerelements (`skin-layout.md` §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlaceInfo {
    /// Anker L, O, R, U.
    pub anchors: [bool; 4],
    /// Ränder l, o, r, u.
    pub margins: [i32; 4],
    /// Größe B, H.
    pub size: (i32, i32),
}

impl PlaceInfo {
    /// Rechteck relativ zum Elternobjekt der Größe `parent` (W, H) nach der Tabelle in §3.
    pub fn place(&self, parent: (i32, i32)) -> Rect {
        let [al, at, ar, ab] = self.anchors;
        let [ml, mt, mr, mb] = self.margins;
        let (x, w) = axis(al, ar, ml, mr, self.size.0, parent.0);
        let (y, h) = axis(at, ab, mt, mb, self.size.1, parent.1);
        Rect::new(x, y, w, h)
    }
}

/// Eine Achse der PlaceInfo-Tabelle: (Position, Länge).
fn axis(a0: bool, a1: bool, m0: i32, m1: i32, len: i32, total: i32) -> (i32, i32) {
    let (p, l) = match (a0, a1) {
        (true, false) => (m0, len),
        (false, true) => (total - m1 - len, len),
        (true, true) => (m0, total - m0 - m1),
        (false, false) => (m0 + (total - (m0 + len + m1)).div_euclid(2), len),
    };
    (p, l.max(0))
}

/// Ein Objekt des Formulars mit berechnetem Rechteck.
#[derive(Debug, Clone)]
pub struct Node {
    /// Art.
    pub kind: NodeKind,
    /// Klasse (`class`; leer bei `control link=…` ohne Klasse).
    pub class: String,
    /// Eingebaute Liste (`control link="…"`, `skin-list-controls.md` §3), z. B. `MLTable`.
    pub link: Option<String>,
    /// Name (`name`), falls vorhanden.
    pub name: Option<String>,
    /// Tiefe im Baum (Wurzel = 0).
    pub depth: usize,
    /// Elternobjekt (Index in [`Form::nodes`]).
    pub parent: Option<usize>,
    /// Hintergrund-Kinder (Indizes) in Dokumentreihenfolge.
    pub items: Vec<usize>,
    /// Steuerelemente (Indizes) in Dokumentreihenfolge.
    pub controls: Vec<usize>,
    /// Eigenschaften (`property`-Elemente).
    pub properties: Vec<Element>,
    /// Layout-Eigenschaften (nur Hintergrundobjekte).
    pub background: Option<BackgroundProps>,
    /// `PlaceInfo` (nur Steuerelemente).
    pub place: Option<PlaceInfo>,
    /// `ZOrder`
    pub zorder: Option<i32>,
    /// Sichtbar: Ergebnis der Bindings auf `Visibility`, sonst [`Node::static_visible`]
    /// (`skin-layout.md` §7.2, §7.5); `false`, solange [`Node::auto_hidden`].
    pub visible: bool,
    /// Sichtbar laut Eigenschaften (`Visible`/`InitialVisible` ≠ False).
    pub static_visible: bool,
    /// Durch `AutoHide` ausgeblendet (`skin-layout.md` §7.5), Stand des letzten Layouts.
    pub auto_hidden: bool,
    /// Verknüpfungen (`Bindings`).
    pub bindings: Vec<Binding>,
    /// `ClipChildren`
    pub clip_children: bool,
    /// Bildeigenschaft (`Texture` bzw. `Skin`), unaufgelöst (`skin-resources.md` §4.1).
    pub texture: Option<TextureRef>,
    /// Hintergrundfarbe, unaufgelöst (`skin-resources.md` §3).
    pub color: Option<ColorRef>,
    /// Einzelbild im Ruhezustand (`State` bei Hintergrundobjekten, sonst 0).
    pub frame: u32,
    /// Einzelbild aus einem Binding auf `State` (Hintergrundobjekte, `skin-layout.md` §7.7);
    /// beim Zeichnen auf 0 … Anzahl−1 begrenzt. `None` = kein Binding mit angebotener Quelle.
    pub bound_frame: Option<i64>,
    /// Verfügbar (`skin-layout.md` §7.10): `false`, wenn ein Binding auf `Accessibility` 0
    /// liefert oder die über `Action` gebundene Aktion nicht verfügbar ist.
    pub available: bool,
    /// Mauszustand für die Einzelbilder eines Knopfs (`ui-behaviour.md` §2.2).
    pub mouse: MouseLook,
    /// Wert eines Schiebereglers während des Ziehens (`ui-behaviour.md` §2.3); hat Vorrang
    /// vor dem Wert der Quelle.
    pub drag_value: Option<f64>,
    /// `Rating` (`skin-layout.md` v0.23 §7.20): Vorschau beim Überfahren (Sterne 1…5).
    pub rating_hover: Option<u8>,
    /// Berechnetes Rechteck (absolut, in Pixeln).
    pub rect: Rect,
    /// Teilerspur eines `LayoutSplitView` (`skin-layout.md` v0.16 §7.14), Stand des letzten
    /// Layouts; `None` ohne Teilung.
    pub splitter: Option<Rect>,
}

impl Node {
    /// Klasse; ohne Klasse der Name der verknüpften Liste (`link`), sonst leer.
    pub fn class_or_link(&self) -> &str {
        match &self.link {
            Some(l) if self.class.is_empty() => l,
            _ => &self.class,
        }
    }
}

/// N13: Grund für ein verborgenes Objekt ([`Form::hidden_reason`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenReason {
    /// ein Elternobjekt ist verborgen
    Parent,
    /// `AutoHide` (`skin-layout.md` §7.5)
    AutoHide,
    /// Binding auf `Visibility` liefert falsch
    Binding,
    /// per Klick/Aktion bzw. Abdocken gesetzt (`<Element>.Visible`, `ActivePage`)
    Override,
    /// `Visible`/`InitialVisible` = False (Eigenschaft oder Skript)
    Property,
    /// nicht aktive Seite einer `LayoutTabbedGroup` (§7.6)
    TabbedPage,
    /// Bildlaufleiste nicht nötig
    Scrollbar,
}

/// Sichtbarkeit eines Objekts eines anderen Formulars im Ruhezustand (`skin-layout.md` §7.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignObject {
    /// Formular.
    pub form: String,
    /// Objektname.
    pub name: String,
    /// Klasse.
    pub class: String,
    /// Sichtbar im Ruhezustand jenes Formulars.
    pub visible: bool,
}

/// H3: Bild, erst beim ersten Zugriff entpackt (verborgene Objekte und nie gezeigte Bilder
/// kosten nur die gepackten Daten). Kopien des Formulars teilen das Ergebnis.
#[derive(Debug, Clone)]
struct LazyImage {
    reference: String,
    data: Option<Arc<[u8]>>,
    cell: Arc<std::sync::OnceLock<Option<Arc<SkinImage>>>>,
    /// Warnliste für Fehler beim Entpacken (Antwort 444), geteilt mit dem Formular.
    late: LateWarnings,
    /// D3: weitere Varianten des Bildsatzes (dpi, Bild) und dpi dieses Bildes
    /// (`ui-scaling.md` §3.2); leer ohne Bildsatz.
    alts: Arc<[(u32, LazyImage)]>,
    dpi: u32,
}

/// BUG-130 (`skin-image-formats.md` §4.5 v1.12): Einzelbild `k` als Farbfläche – alle Pixel
/// gleich und `ifam` nennt für das Einzelbild X = Y. Ohne `ifam` (ACS5) oder mit X ≠ Y wird
/// nach Streckmodus gezeichnet. Umgewandelte ACS3/ACS4-Skins haben `ifam` aus der Umwandlung
/// (Antwort 569, `SkinImage::reference_ifam`). Liefert die Farbe.
fn colour_area(
    img: &SkinImage,
    k: u32,
    px: &jam_skin_format::image::Pixels,
    src: Rect,
) -> Option<[u8; 4]> {
    let (x, y) = *img.ifam.as_ref()?.entries.get(k as usize)?;
    if x != y {
        return None;
    }
    uniform_color(px.width, &px.data, src)
}

/// D3: Varianten je entpacktem Grundbild (Adresse → schwacher Verweis, dpi, Varianten). Der
/// schwache Verweis hält die Adresse fest, solange der Eintrag besteht.
type VariantMap =
    std::collections::HashMap<usize, (std::sync::Weak<SkinImage>, u32, Arc<[(u32, LazyImage)]>)>;

static VARIANTS: std::sync::Mutex<Option<VariantMap>> = std::sync::Mutex::new(None);

fn register_variants(img: &Arc<SkinImage>, dpi: u32, alts: &Arc<[(u32, LazyImage)]>) {
    if alts.is_empty() {
        return;
    }
    if let Ok(mut m) = VARIANTS.lock() {
        let m = m.get_or_insert_with(Default::default);
        if m.len() > 4096 {
            m.retain(|_, v| v.0.strong_count() > 0);
        }
        m.insert(
            Arc::as_ptr(img) as usize,
            (Arc::downgrade(img), dpi, alts.clone()),
        );
    }
}

/// D3 (`ui-scaling.md` §1): Ziel-dpi beim Faktor `pct` Prozent: 96 · s.
pub fn target_dpi(pct: u16) -> u32 {
    (96.0 * f64::from(pct) / 100.0).round() as u32
}

/// D3: Variante von `img` für den Faktor `s` (Prozent): (Bild, Dichte relativ zu `img`).
/// `None`, wenn `img` keinen Bildsatz hat oder das Grundbild schon passt.
fn variant_for(img: &SkinImage, pct: u16) -> Option<(Arc<SkinImage>, f32)> {
    let key = img as *const SkinImage as usize;
    let (dpi, alts) = {
        let m = VARIANTS.lock().ok()?;
        let (weak, dpi, alts) = m.as_ref()?.get(&key)?;
        // derselbe Speicher wie beim Eintragen?
        let base = weak.upgrade()?;
        if Arc::as_ptr(&base) as usize != key {
            return None;
        }
        (*dpi, alts.clone())
    };
    let target = target_dpi(pct);
    // kleinste Variante mit dpi ≥ Ziel, sonst die größte (Grundbild eingeschlossen)
    let all = std::iter::once(dpi).chain(alts.iter().map(|a| a.0));
    let pick = all
        .clone()
        .filter(|&d| d >= target)
        .min()
        .or_else(|| all.max())?;
    if pick == dpi {
        return None;
    }
    let (vd, v) = alts.iter().find(|a| a.0 == pick)?;
    let v = v.get()?.clone();
    // gleich viele Einzelbilder, sonst passt die Variante nicht
    (v.frame_count() == img.frame_count()).then_some((v, *vd as f32 / dpi as f32))
}

/// Warnungen, die erst beim Zeichnen entstehen (Antwort 444); geteilt zwischen Formular und
/// seinen Bildern.
type LateWarnings = Arc<std::sync::Mutex<Vec<String>>>;

impl LazyImage {
    fn missing(reference: &str) -> LazyImage {
        LazyImage {
            reference: reference.to_owned(),
            data: None,
            cell: Arc::new(std::sync::OnceLock::from(None)),
            late: LateWarnings::default(),
            alts: Arc::new([]),
            dpi: 96,
        }
    }

    fn get(&self) -> Option<&Arc<SkinImage>> {
        self.cell
            .get_or_init(|| {
                let data = self.data.as_ref()?;
                match read_image(data) {
                    Ok(i) => {
                        let img = Arc::new(i);
                        register_variants(&img, self.dpi, &self.alts);
                        Some(img)
                    }
                    Err(e) => {
                        // Signatur wurde beim Laden geprüft; Fehler im Inhalt erst jetzt:
                        // auf stderr und in die Warnliste (Antwort 444)
                        let msg = format!("Bild „{}“ nicht lesbar: {e}", self.reference);
                        eprintln!("{msg}");
                        let mut late = self.late.lock().unwrap_or_else(|p| p.into_inner());
                        if !late.contains(&msg) {
                            late.push(msg);
                        }
                        None
                    }
                }
            })
            .as_ref()
    }

    /// Schon entpackt?
    fn decoded(&self) -> bool {
        self.cell.get().is_some_and(Option::is_some)
    }
}

/// Ein Formular (Layout-Dokument) mit aufgelösten Bildern.
#[derive(Debug, Clone)]
pub struct Form {
    name: String,
    nodes: Vec<Node>,
    /// H5c: erstes Objekt je Name und je `link` (klein); Bindings suchen ihre Quelle sonst
    /// in allen Objekten (große ACS4-Layouts: quadratisch).
    name_index: HashMap<String, usize>,
    /// BUG-129: Elementnamen aller Formulare des Skins (klein; vom Player gesetzt), für
    /// `FindObject` aus Skripten von Schema-Providern
    foreign_elements: Arc<std::collections::HashSet<String>>,
    link_index: HashMap<String, usize>,
    /// H5c: per Klick gesetzte Sichtbarkeit von Objekten (`<Element>.Visible`, `ActivePage`).
    vis_override: HashMap<usize, bool>,
    /// BUG-082: beim Abdocken verborgener Dock-Bereich → mit ihm verborgene, dadurch leere
    /// Elternbereiche (ohne Textur und Bedienelemente)
    undock_hidden: HashMap<usize, Vec<usize>>,
    /// S10 (BUG-065): Bibliothekszeile unter der Maus (`RowColorHoveredText`)
    library_hover: Option<crate::library::LibraryHit>,
    /// N5 (BUG-085): gekürzte Zelltexte der Bibliothekslisten je (Liste, Art, Breite, Text);
    /// das Kürzen misst den Text mehrfach und lief bei jedem Bild und jeder Trefferprüfung.
    ellipsis_cache: std::cell::RefCell<HashMap<(usize, u8, i32, String), String>>,
    /// N5: Listenschritte nur für die Lage aufbauen (ohne Texte), siehe `list_geom`.
    geom_only: std::cell::Cell<bool>,
    /// H5c: Stelle des letzten Drucks (Menüs von Aktionen ohne `PopupMenu` dort öffnen).
    last_press: Option<(i32, i32)>,
    /// H5c: per Klick geschriebene andere Pins von Objekten (Index, Pin klein).
    pin_writes: HashMap<(usize, String), ExprValue>,
    images: HashMap<String, LazyImage>,
    warnings: Vec<String>,
    /// Warnungen beim ersten Zeichnen (Antwort 444).
    late_warnings: LateWarnings,
    resources: Resources,
    providers: SkinProviders,
    /// Eigenschaften des Formulars im Schema (`skin/forms/form`).
    form_props: Vec<Element>,
    /// Eingebaute Quellen (Vorgabe: Ruhezustand, `skin-data-providers.md` §10).
    pin_source: Arc<dyn PinSource>,
    /// Namen der Formulare (Schema und dieses Formular) für `<Formular>.Pin`.
    form_names: Vec<String>,
    /// Objekte anderer Formulare, die als Quelle gebraucht werden (§7.9).
    foreign: Vec<ForeignObject>,
    /// In `LayoutDockSite`-Objekte eingebettete Formulare (§7.12).
    docked: Vec<DockedForm>,
    /// Dieses Formular ist in einen Dock-Bereich eingebettet und gilt als sichtbar
    /// (`skin-data-providers.md` §10 v0.6).
    embedded: bool,
    /// Zahl der beim Laden gelesenen Layout-Dokumente (BUG-003).
    documents_loaded: usize,
    /// Schriften des Skins (`skin-text.md` §3).
    fonts: Arc<FontDb>,
    /// Sprachtabellen (`skin-text.md` §1.1).
    localization: Localization,
    /// Text zeichnen (`skin-render --no-text` schaltet ab, `skin-text.md` §7 v0.3).
    text_enabled: bool,
    /// Skripte (`skin-script-runtime.md` §2.1): Programme, Zustand, Protokoll.
    scripts: script_host::ScriptState,
    /// Abgedockte Formulare (Skript `Undock`, §7.12); `Dock` bettet sie wieder ein.
    undocked: Vec<DockedForm>,
    /// BUG-112: geteilte Änderungen für die übrigen Formulare des Skins
    shared: shared::SharedChanges,
    /// Antwort 548: geöffnetes `CustomContextMenu` (Weg zum Formular, Providername)
    custom_menu: Option<(Vec<usize>, String)>,
    /// BUG-137: `WindowState` des Fensters (`wsNormal`/`wsMaximized`), vom Player gesetzt.
    window_state: &'static str,
    /// BUG-137: von einem Skript gewünschte Größe des eigenen Fensters (`Set('Width'/'Height')`
    /// am Formular; 1 = Mindestgröße), vom Player abgeholt.
    size_request: Option<(Option<u32>, Option<u32>)>,
    /// Wurzel-Rechteck des letzten Layouts (Neuberechnung nach Skriptänderungen).
    last_root: Option<Rect>,
    /// Aktions-Schnittstelle des Players (`Execute` an Aktionen); `None` = nur Protokoll.
    actions: Option<Arc<dyn ActionHandler>>,
    /// Maus-Eingabe (`ui-behaviour.md`, Testversion T3).
    input: input::InputState,
    /// Zeit seit Titelbeginn für die Laufschrift (`skin-displays.md` §4.3); `None` = Ruhelage.
    running_ms: Option<u64>,
    /// Bedienzustand der Playlists (Knoten → Auswahl, Fokus, Bildlauf; T4).
    playlist_ui: HashMap<usize, PlaylistUi>,
    /// Zwischenspeicher der Playlist (Gruppen, Zeilen; H3).
    pl_cache: std::cell::RefCell<lists::PlCache>,
    /// Vom Benutzer verschobene Teiler (`LayoutSplitView`, W2): Größe des Nicht-Client-Kinds.
    split_sizes: HashMap<usize, i32>,
    /// Bildlauf der `LayoutScrollView` (W4): Knoten → Versatz und Inhaltskennung.
    scroll_views: HashMap<usize, scroll::ScrollViewState>,
    /// Hervorgehobene Zeile mehrzeiliger Texte in einer Ansicht (X5): Text → Zeile, Farbe.
    line_marks: HashMap<usize, scroll::LineMark>,
    /// Fenster hat den Tastaturfokus (Listen: `…Inactive`-Farben ohne Fokus; U2).
    list_active: bool,
    /// Zeittakt: Timer, Verzögerer, Animatoren, `OnResize` (T6).
    runtime: runtime::Runtime,
    /// Gruppe `menu` des Schemas (`ui-menus.md` §1); `None` = keine (U3).
    menu_props: Option<Vec<Element>>,
    /// Spektrumanzeigen (U4).
    visual: visual::VisualState,
    /// Schnellsuche der Playlist (V4).
    /// Schnellsuchen je Liste (BUG-119, [`SearchTarget`])
    searches: [QuickSearch; 3],
    /// BUG-116/124: Inhalt eines `LayoutScrollView` zählt nicht zur Mindestgröße und wird in
    /// eigener Höhe angeordnet – nur in eigenen Fenstern des Skins
    /// ([`Form::set_scroll_content_free`]); sonst wie vor BUG-116.
    scroll_content_free: bool,
    /// Rückmeldung beim Ziehen in einer Playlist (F6a, BUG-031).
    pl_drag: Option<lists::PlDrag>,
    /// Bildlauf einer Bibliotheksliste durch eine `ScrollBar` des Skins (F6b, BUG-040)
    library_scroll: Option<(bool, usize)>,
    /// Wellenform und eingebaute Visualisierung (V4).
    wave: wave::WaveState,
}

/// Ein gezeichneter Text (`skin-text.md` §7).
#[derive(Debug, Clone, PartialEq)]
pub struct TextItem {
    /// Objekt (Index in [`Form::nodes`]).
    pub node: usize,
    /// Text nach `@Lng`-Ersetzung.
    pub text: String,
    /// Satz und Abdeckung.
    pub layout: TextLayout,
}

/// Schluss der Warnung zu einer nicht angebotenen Quelle (§7.2).
const MISSING_SOURCE: &str = " für Visibility noch nicht angeboten, Objekt bleibt sichtbar";

fn is_missing_source_warning(w: &str) -> bool {
    w.starts_with("Quelle „") && w.ends_with(MISSING_SOURCE)
}

/// H5d: Ab so vielen gepackten Bildern entpackt [`Form::render`] sie vorab parallel.
const PREFETCH_MIN: usize = 16;
/// H5d: höchstens so viele Fäden dafür.
const PREFETCH_THREADS: usize = 8;

/// Zustand eines Ladevorgangs (über alle verschachtelten Formulare).
#[derive(Debug, Default)]
struct LoadCtx {
    /// Formulare, die gerade geladen werden (Zyklenschutz, §7.9, §7.12).
    visited: Vec<String>,
    /// Gelesene Layout-Dokumente.
    loads: usize,
    /// Schriften des Skins, einmal je Ladevorgang gelesen.
    fonts: Option<Arc<FontDb>>,
    /// Ruhezustand der für §7.9 berechneten Formulare (Schlüssel: Name ohne Endung, klein);
    /// `None` = nicht ladbar. Jedes Formular wird so höchstens einmal geladen (BUG-003).
    rest: HashMap<String, Option<RestForm>>,
    /// Nachschlagetabelle der Ressourcen, einmal je Ladevorgang gebaut (H5b: große
    /// ACS4-Skins haben tausende Bilder; `Skin::resolve` durchsucht je Verweis alles).
    index: Option<Arc<ResourceIndex>>,
    /// Schema-Dokument (H5b: einmal je Ladevorgang gelesen; äußeres `None` = noch nicht).
    schema: Option<Option<Element>>,
    /// Übersetzte Skripte und ihre Warnungen (H5b).
    scripts: Option<ScriptCache>,
    /// Sprachtabellen (H5b).
    localization: Option<Localization>,
    /// H5c: vorgemerkte Bilder aller Formulare dieses Ladevorgangs (Schlüssel: Verweis, klein)
    /// mit der Warnung beim Auflösen. Formulare teilen so gepackte Daten und das Entpackte.
    images: ImageCache,
    /// H5c: fertig geladene Formulare (Schlüssel: Name ohne Endung, klein), die nicht vom
    /// Zyklenschutz abhingen; ein weiteres Laden (Dock-Bereich, Nebenfenster) kopiert sie.
    forms: HashMap<String, Form>,
    /// H5d: gelesene Layouts (Schlüssel: Ressourcenname) als Wurzel-Container mit Warnungen.
    roots: HashMap<String, Arc<(Element, Vec<String>)>>,
    /// H5c: wie oft der Zyklenschutz ein Formular übersprungen hat (Formulare, bei denen das
    /// geschah, hängen vom Ladeweg ab und kommen nicht in `forms`).
    skips: usize,
    /// H5c (Antwort 451 Nr. 2): benannte Objekte der Formulare, in deren Dock-Bereiche das
    /// gerade geladene Formular eingebettet wird (innerstes zuletzt). Sie werden selbst gerade
    /// geladen (Zyklenschutz), liefern ihre Objekte aber schon.
    parents: Vec<Vec<ForeignObject>>,
    /// BUG-129 Rest 2: Elementnamen aller Layout-Dokumente des Skins ([`skin_element_names`]),
    /// einmal je Ladevorgang; jedes geladene Formular (auch eingebettete) kennt sie von Anfang
    /// an, bevor sein Formularskript beim ersten Layout läuft.
    element_names: Option<Arc<std::collections::HashSet<String>>>,
}

/// Vorgemerkte Bilder eines Ladevorgangs mit der Warnung beim Auflösen (H5c).
type ImageCache = HashMap<String, (LazyImage, Vec<String>)>;

/// Übersetzte Skripte eines Skins und Warnungen beim Übersetzen.
type ScriptCache = (
    HashMap<String, Option<Arc<jam_skin_format::script::Program>>>,
    Vec<String>,
);

/// Ruhezustand eines anderen Formulars (§7.9): benannte Objekte und Warnungen.
#[derive(Debug, Clone)]
struct RestForm {
    objects: Vec<ForeignObject>,
    unstable: Vec<String>,
}

impl RestForm {
    /// Ruhezustand von `other`: Layout in seiner Mindestgröße, benannte Objekte.
    fn of(mut other: Form) -> RestForm {
        let size = other.min_size();
        other.layout(size);
        RestForm {
            objects: other
                .nodes
                .iter()
                .filter_map(|n| {
                    Some(ForeignObject {
                        form: other.name.clone(),
                        name: n.name.clone()?,
                        class: n.class_or_link().to_owned(),
                        visible: n.visible,
                    })
                })
                .collect(),
            unstable: other
                .warnings
                .iter()
                .filter(|w| w.contains("nicht stabil"))
                .map(|w| format!("{}: {w}", other.name))
                .collect(),
        }
    }
}

/// Lädt mehrere Formulare eines Skins mit gemeinsamem Zustand (H5b): Nachschlagetabelle,
/// Schriften und Ruhezustände anderer Formulare (§7.9) werden nur einmal berechnet. Ein
/// Fenster mit Hauptformular und Nebenfenstern (Equalizer, InfoBox, Tray …) brauchte sonst
/// für jedes Nebenfenster das Hauptformular erneut (große ACS4-Skins: je Ladung zig ms).
/// Jedes [`FormLoader::load`] liefert dasselbe wie [`Form::load`].
#[derive(Debug)]
pub struct FormLoader<'a> {
    skin: &'a Skin,
    ctx: LoadCtx,
}

impl<'a> FormLoader<'a> {
    /// Neuer Lader für `skin`.
    pub fn new(skin: &'a Skin) -> Self {
        FormLoader {
            skin,
            ctx: LoadCtx::default(),
        }
    }

    /// Lädt das Formular `name` (wie [`Form::load`]). Sein Ruhezustand wird für spätere
    /// Formulare gemerkt, die Quellen darin haben (§7.9).
    pub fn load(&mut self, name: &str) -> Result<Form, EngineError> {
        self.ctx.loads = 0;
        self.ctx.visited.clear();
        let mut form = Form::load_with(self.skin, name, &mut self.ctx)?;
        form.documents_loaded = self.ctx.loads;
        let key = jam_skin_format::strip_extension(&form.name).to_ascii_lowercase();
        self.ctx
            .rest
            .entry(key)
            .or_insert_with(|| Some(RestForm::of(form.clone())));
        Ok(form)
    }

    /// Der Skin dieses Laders.
    pub fn skin(&self) -> &'a Skin {
        self.skin
    }
}

/// BUG-115 (`skin-data-providers.md` „Eigene Formulare des Skins als Fenster“): Formulare aus
/// `<forms>` mit `master` und eigener Layoutdatei, in Reihenfolge des Schemas, als (Name,
/// `master`). Ob ein Dock-Bereich sie zeigt bzw. ob es ein festes Formular ist, prüft der
/// Aufrufer (BUG-122, v0.10).
pub fn skin_window_forms(skin: &Skin) -> Vec<(String, String)> {
    let Some(schema) = load_schema(skin) else {
        return Vec::new();
    };
    let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
    schema
        .children_named("forms")
        .flat_map(|f| f.children_named("form"))
        .filter_map(|f| {
            let master = f
                .get_attr("master")
                .map(str::trim)
                .filter(|m| !m.is_empty())?;
            Some((f.get_attr("name")?, master))
        })
        .filter(|(n, _)| {
            skin.resources
                .iter()
                .any(|r| r.kind == ResourceKind::Layout && stem(&r.name) == stem(n))
        })
        .map(|(n, m)| (n.to_owned(), m.to_owned()))
        .collect()
}

/// BUG-129 Rest (`skin-kompatibilitaet.md` K11): Namen aller Layout-Elemente (`item`) und
/// Steuerelemente (`control`) in allen Layout-Dokumenten des Skins, klein geschrieben – auch
/// von Formularen, die (noch) nicht geladen sind (`MusicLibraryWindow`, `PlaylistWindow`).
/// `FindObject` findet sie damit über Fenstergrenzen; `Set` geht über die geteilten
/// Änderungen an das Formular, das sie hat.
pub fn skin_element_names(skin: &Skin) -> std::collections::HashSet<String> {
    fn walk(e: &Element, out: &mut std::collections::HashSet<String>) {
        if e.name == "item" || e.name == "control" {
            if let Some(n) = e.get_attr("name").map(str::trim).filter(|n| !n.is_empty()) {
                out.insert(n.to_ascii_lowercase());
            }
        }
        for c in &e.children {
            walk(c, out);
        }
    }
    let mut out = std::collections::HashSet::new();
    for r in skin
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Layout)
    {
        if let Ok((_, doc)) = read_any(&r.data) {
            for root in doc.roots.iter().filter(|e| e.name != "skin") {
                walk(root, &mut out);
            }
        }
    }
    out
}

/// Ein in einen Dock-Bereich eingebettetes Formular (`skin-layout.md` §7.12).
#[derive(Debug, Clone)]
struct DockedForm {
    /// Index des `LayoutDockSite`-Objekts.
    node: usize,
    form: Box<Form>,
    /// Mindestgröße des Formulars im angedockten Zustand (§7.12 v0.12).
    docked_min: (i32, i32),
    /// BUG-137 Teil 2 (Antwort 570): Rechteck des Dock-Bereichs samt `ContentExtends` (die
    /// Ränder, die das Formular um seinen Inhalt legt) aus dem letzten fertigen Layout – beim
    /// Abdocken die Größe des eigenen Fensters.
    undock_rect: Option<Rect>,
}

/// Wurzel-Container eines Layout-Dokuments (§7.8) und die Warnungen beim Lesen.
fn prepare_root(data: &[u8], name: &str) -> Result<(Element, Vec<String>), EngineError> {
    let (_, doc) = read_any(data).map_err(EngineError::Format)?;
    let warnings: Vec<String> = doc.warnings.iter().map(|w| w.to_string()).collect();
    let layout = doc
        .roots
        .iter()
        .find(|e| e.name == "layout")
        // Stufe 1 (`skin-legacy-aimp2.md` §2): Wurzel `<item class="Item">`
        .or_else(|| doc.roots.iter().find(|e| e.name == "item"))
        .ok_or_else(|| EngineError::Invalid(format!("„{name}“ hat keine Wurzel `layout`")))?;
    // §7.8: `layout` selbst ist der Wurzel-Container, `item`/`control` darunter sind
    // seine Kinder. Seine Attribute AllowResizeBy… gelten für diesen Container.
    let has_children = layout
        .children_named("items")
        .any(|i| i.children_named("item").next().is_some())
        || layout
            .children_named("controls")
            .any(|i| i.children_named("control").next().is_some());
    if !has_children {
        return Err(EngineError::Invalid(format!(
            "„{name}“ hat weder `item` noch `control`"
        )));
    }
    // Wurzel `item` (Stufe 1): ihre Eigenschaften gelten für den Wurzel-Container.
    let mut root_props = if layout.name == "item" {
        layout
            .children_named("properties")
            .next()
            .cloned()
            .unwrap_or_else(|| Element::new("properties"))
    } else {
        Element::new("properties")
    };
    for a in ["AllowResizeByWidth", "AllowResizeByHeight"] {
        if let Some(v) = layout.get_attr(a) {
            root_props =
                root_props.child(Element::new("property").attr("name", a).attr("value", v));
        }
    }
    let mut root = Element::new("item")
        .attr("class", "layout")
        .child(root_props);
    root.children.extend(
        layout
            .children
            .iter()
            .filter(|c| c.name == "items" || c.name == "controls")
            .cloned(),
    );
    Ok((root, warnings))
}

/// Sucht das Schema-Dokument (Typ 3, Wurzel `skin`); bevorzugt die Ressource `Schema`.
pub fn load_schema(skin: &Skin) -> Option<Element> {
    let root_of = |data: &[u8]| {
        read_any(data)
            .ok()
            .and_then(|(_, d)| d.roots.into_iter().find(|e| e.name == "skin"))
    };
    if let Some(r) = skin.resolve(Some(ResourceKind::Layout), "Schema") {
        if let Some(e) = root_of(&r.data) {
            return Some(e);
        }
    }
    skin.resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Layout)
        .find_map(|r| root_of(&r.data))
}

/// D0d: Mindestbreite eines Nachbarbereichs neben einem Dock-Bereich (schmalere Streifen sind
/// Ränder).
pub const SIDE_NEIGHBOR_MIN_W: i32 = 48;

/// Höchstzahl der Layout-Durchläufe im iterativen Ablauf (`skin-layout.md` §7.5).
pub const MAX_LAYOUT_PASSES: usize = 4;

/// Hinweistext eines leeren `SearchEdit` (`skin-list-controls.md` §2.1, Sprache `english`).
pub const SEARCH_HINT: &str = "Quick search";

/// Höchste Verschachtelung von Providern, deren Eingänge an andere Provider gebunden sind.
const MAX_PROVIDER_DEPTH: usize = 64;

/// Größte erlaubte Formulargröße je Richtung.
pub const MAX_FORM_SIZE: u32 = 16384;

impl Form {
    /// Lädt das Formular `name` (Layout-Dokument, Typ 3) aus einem Skin.
    pub fn load(skin: &Skin, name: &str) -> Result<Form, EngineError> {
        let mut ctx = LoadCtx::default();
        let mut form = Self::load_with(skin, name, &mut ctx)?;
        form.documents_loaded = ctx.loads;
        Ok(form)
    }

    /// Zahl der Layout-Dokumente, die [`Form::load`] für dieses Formular geladen hat (es
    /// selbst, eingebettete Formulare und Formulare für Quellen nach §7.9; BUG-003).
    pub fn documents_loaded(&self) -> usize {
        self.documents_loaded
    }

    /// Wie [`Form::load`]; `visited` enthält die Formulare, die gerade geladen werden
    /// (Schutz vor Zyklen bei formularübergreifenden Quellen, §7.9).
    fn load_with(skin: &Skin, name: &str, ctx: &mut LoadCtx) -> Result<Form, EngineError> {
        let cache_key = jam_skin_format::strip_extension(name).to_ascii_lowercase();
        if let Some(f) = ctx.forms.get(&cache_key) {
            return Ok(f.clone());
        }
        let skips = ctx.skips;
        ctx.loads += 1;
        let res = skin
            .resolve(Some(ResourceKind::Layout), name)
            .ok_or_else(|| EngineError::NotFound(format!("Formular „{name}“")))?;
        // H5d: gelesenes Layout je Ressource einmal je Ladevorgang (Dock-Bereiche, §7.9 und
        // Nebenfenster laden dieselben Formulare mehrfach; große ACS4-Layouts kosten je Lesen
        // 10–25 ms)
        let prepared = match ctx.roots.get(&res.name) {
            Some(p) => p.clone(),
            None => {
                let p = Arc::new(prepare_root(&res.data, name)?);
                ctx.roots.insert(res.name.clone(), p.clone());
                p
            }
        };
        let mut warnings: Vec<String> = prepared.1.clone();
        let schema = ctx.schema.get_or_insert_with(|| load_schema(skin)).clone();
        let (resources, providers, form_props) = match &schema {
            Some(sc) => {
                let r = Resources::from_schema(sc, &mut warnings);
                let p = SkinProviders::from_schema(sc, &mut warnings);
                let f = schema_form(sc, &res.name)
                    .map(props::properties)
                    .unwrap_or_default();
                (r, p, f)
            }
            None => Default::default(),
        };
        // BUG-122: Fenster-Eigenschaften eigener Formulare auch aus dem Layout-Dokument, falls
        // das Schema sie nicht nennt (`InitialVisible`, `RegisterInMenu`, `DisplayName`)
        let mut form_props = form_props;
        for p in props::properties(&prepared.0) {
            let name = p.get_attr("name").unwrap_or_default();
            let window_prop = [
                "InitialVisible",
                "RegisterInMenu",
                "DisplayName",
                "Placement",
            ]
            .iter()
            .any(|k| k.eq_ignore_ascii_case(name));
            if window_prop && props::value(&form_props, name).is_none() {
                form_props.push(p.clone());
            }
        }
        // Standardformulare des Players gelten immer als Formulare [UNBESTÄTIGT, Rückfrage 51]
        let mut form_names: Vec<String> = ["AIMPMainForm", "PlaylistFrame"]
            .iter()
            .map(|s| s.to_string())
            .chain([res.name.clone()])
            .collect();
        if let Some(sc) = &schema {
            form_names.extend(
                sc.children_named("forms")
                    .flat_map(|f| f.children_named("form"))
                    .filter_map(|f| f.get_attr("name"))
                    .map(str::to_owned),
            );
        }
        let mut form = Form {
            name: res.name.clone(),
            nodes: Vec::new(),
            name_index: HashMap::new(),
            foreign_elements: ctx
                .element_names
                .get_or_insert_with(|| Arc::new(skin_element_names(skin)))
                .clone(),
            link_index: HashMap::new(),
            vis_override: HashMap::new(),
            undock_hidden: HashMap::new(),
            library_hover: None,
            ellipsis_cache: Default::default(),
            geom_only: Default::default(),
            last_press: None,
            pin_writes: HashMap::new(),
            images: HashMap::new(),
            warnings,
            late_warnings: LateWarnings::default(),
            resources,
            providers,
            form_props,
            pin_source: Arc::new(crate::reststate::rest_for_form(&res.name)),
            form_names,
            foreign: Vec::new(),
            docked: Vec::new(),
            embedded: false,
            documents_loaded: 1,
            fonts: ctx
                .fonts
                .get_or_insert_with(|| Arc::new(FontDb::from_skin(skin)))
                .clone(),
            localization: ctx
                .localization
                .get_or_insert_with(|| Localization::from_skin(skin, schema.as_ref()))
                .clone(),
            text_enabled: true,
            scripts: Default::default(),
            undocked: Vec::new(),
            shared: Default::default(),
            custom_menu: None,
            window_state: "wsNormal",
            size_request: None,
            last_root: None,
            actions: None,
            input: Default::default(),
            running_ms: None,
            playlist_ui: HashMap::new(),
            pl_cache: Default::default(),
            split_sizes: HashMap::new(),
            scroll_views: HashMap::new(),
            line_marks: HashMap::new(),
            list_active: true,
            runtime: Default::default(),
            menu_props: schema.as_ref().and_then(menu_skin::menu_group),
            visual: Default::default(),
            searches: Default::default(),
            scroll_content_free: false,
            pl_drag: None,
            library_scroll: None,
            wave: Default::default(),
        };
        let (programs, script_warnings) = ctx
            .scripts
            .get_or_insert_with(|| script_host::ScriptState::compile(skin))
            .clone();
        form.warnings.extend(script_warnings);
        form.scripts = script_host::ScriptState::with_programs(skin, programs);
        form.build(&prepared.0, None, 0);
        form.index_names();
        let index = ctx
            .index
            .get_or_insert_with(|| Arc::new(ResourceIndex::new(skin)))
            .clone();
        form.preload_images(skin, &index, &mut ctx.images);
        form.refresh_bindings();
        ctx.visited.push(form.name.clone());
        form.load_docked(skin, ctx);
        if let Some(sc) = &schema {
            form.load_foreign(skin, sc, ctx);
        }
        ctx.visited.pop();
        // H5c: Quellen aus anderen und eingebetteten Formularen sind erst jetzt bekannt; die
        // Warnungen des ersten Durchlaufs entstehen beim zweiten neu, falls noch nötig
        form.warnings.retain(|w| !is_missing_source_warning(w));
        form.refresh_bindings();
        if ctx.skips == skips {
            ctx.forms.insert(cache_key, form.clone());
        }
        Ok(form)
    }

    /// Eingebettete Formulare (§7.12): Jedes `LayoutDockSite` zeigt das Formular, das in
    /// `AllowedForms` als `default` steht (Name ohne Beachtung der Groß-/Kleinschreibung).
    fn load_docked(&mut self, skin: &Skin, ctx: &mut LoadCtx) {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            if n.kind != NodeKind::Background || !n.class.eq_ignore_ascii_case("LayoutDockSite") {
                continue;
            }
            let label = n.name.clone().unwrap_or_else(|| n.class.clone());
            // nur `default`; ohne `default` bleibt der Bereich leer [UNBESTÄTIGT, Rückfrage 55]
            let Some(fname) = props::find(&n.properties, "AllowedForms")
                .and_then(|p| p.get_attr("default"))
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
            else {
                continue;
            };
            if ctx.visited.iter().any(|v| stem(v) == stem(&fname)) {
                ctx.skips += 1;
                self.warnings.push(format!(
                    "„{label}“: Formular „{fname}“ wird bereits geladen (Zyklus), Dock-Bereich bleibt leer"
                ));
                continue;
            }
            ctx.parents.push(self.named_objects());
            let loaded = Form::load_with(skin, &fname, ctx);
            ctx.parents.pop();
            match loaded {
                Ok(mut f) => {
                    f.embedded = true;
                    let docked_min = f.docked_min_size();
                    self.warnings
                        .extend(f.warnings.iter().map(|w| format!("{}: {w}", f.name)));
                    self.docked.push(DockedForm {
                        undock_rect: None,
                        node: i,
                        form: Box::new(f),
                        docked_min,
                    });
                }
                Err(e) => self
                    .warnings
                    .push(format!("„{label}“: eingebettetes Formular: {e}")),
            }
        }
    }

    /// `ContentExtends` (L, T, R, B) von Objekt `i` (§7.12 v0.11); ohne Angabe 0.
    fn content_extends(&self, i: usize) -> [i32; 4] {
        props::value(&self.nodes[i].properties, "ContentExtends")
            .and_then(props::parse_list::<4>)
            .unwrap_or([0; 4])
    }

    /// Das in Objekt `i` (`LayoutDockSite`) eingebettete Formular (§7.12). Seine Rechtecke
    /// sind nach [`Form::layout`] absolut im Fenster dieses Formulars.
    pub fn docked_form(&self, i: usize) -> Option<&Form> {
        self.docked.iter().find(|d| d.node == i).map(|d| &*d.form)
    }

    /// N0 (BUG-082): eingebettetes Formular nach Namen (ohne Endung, ohne Groß-/Kleinschreibung);
    /// Rechtecke wie bei [`Form::docked_form`] absolut im Fenster.
    pub fn docked_form_named(&self, name: &str) -> Option<&Form> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        self.docked
            .iter()
            .find(|d| stem(&d.form.name) == stem(name))
            .map(|d| &*d.form)
            // N7: auch tiefer eingebettet
            .or_else(|| {
                self.docked
                    .iter()
                    .find_map(|d| d.form.docked_form_named(name))
            })
    }

    /// N7 (BUG-082): Enthält das Formular selbst Baum oder Tabelle der Bibliothek (Element mit
    /// `link` `MLTable` bzw. `MLGroupingTree`)?
    pub fn has_library_lists(&self) -> bool {
        self.nodes.iter().any(|n| {
            n.link.as_deref().is_some_and(|l| {
                l.eq_ignore_ascii_case("MLTable") || l.eq_ignore_ascii_case("MLGroupingTree")
            })
        })
    }

    /// N7 (BUG-082): Name des eingebetteten Formulars mit der Bibliothek, erkannt an ihren
    /// Steuerelementen statt am Namen (M5: `ml`), auch tiefer eingebettet.
    pub fn docked_library_form(&self) -> Option<&str> {
        self.docked
            .iter()
            .find(|d| d.form.has_library_lists())
            .map(|d| d.form.name())
            .or_else(|| {
                self.docked
                    .iter()
                    .find_map(|d| d.form.docked_library_form())
            })
    }

    /// Wie [`Form::docked_form_named`], veränderbar.
    pub fn docked_form_named_mut(&mut self, name: &str) -> Option<&mut Form> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let k = self
            .docked
            .iter()
            .position(|d| stem(&d.form.name) == stem(name));
        match k {
            Some(k) => Some(&mut *self.docked[k].form),
            // N7: auch tiefer eingebettet
            None => self
                .docked
                .iter_mut()
                .find_map(|d| d.form.docked_form_named_mut(name)),
        }
    }

    /// BUG-086: Enthält das Formular (oder ein darin eingebettetes) eine Playlist (Element mit
    /// `link` `Playlist`)?
    pub fn has_playlist_list(&self) -> bool {
        (0..self.nodes.len()).any(|k| self.is_playlist(k))
            || self.docked.iter().any(|d| d.form.has_playlist_list())
    }

    /// BUG-086 (M5: `ml` vor `playlistframe`): das als Playlist ablösbare eingebettete Formular
    /// (direkt eingebettet): zuerst eines mit Playlist, das nicht selbst die Bibliothek ist,
    /// sonst das erste, das nicht die Bibliothek ist. Die Bibliothek wird nie als Playlist
    /// abgelöst.
    pub fn detachable_playlist_form(&self) -> Option<&str> {
        let lib = |f: &Form| f.has_library_lists();
        self.docked
            .iter()
            .find(|d| !lib(&d.form) && d.form.has_playlist_list())
            .or_else(|| self.docked.iter().find(|d| !lib(&d.form)))
            .map(|d| d.form.name())
    }

    /// Namen der eingebetteten Formulare; sie öffnen kein eigenes Fenster (§7.12).
    pub fn docked_form_names(&self) -> Vec<&str> {
        self.docked.iter().map(|d| d.form.name()).collect()
    }

    /// H5d (Antwort 470 ff.): `<Formular>.Visible` für ein eingebettetes Formular – blendet
    /// seinen Dock-Bereich ein bzw. aus (auch in eingebetteten Formularen gesucht). Liefert
    /// die neue Sichtbarkeit; `None`, wenn kein Dock-Bereich dieses Formular zeigt.
    pub fn toggle_docked(&mut self, name: &str) -> Option<bool> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let want = stem(name);
        if let Some(node) = self
            .docked
            .iter()
            .find(|d| stem(&d.form.name) == want)
            .map(|d| d.node)
        {
            let shown = !self.nodes[node].visible;
            self.vis_override.insert(node, shown);
            self.refresh_bindings();
            return Some(shown);
        }
        let mut docked = std::mem::take(&mut self.docked);
        let r = docked.iter_mut().find_map(|d| d.form.toggle_docked(name));
        self.docked = docked;
        if r.is_some() {
            self.refresh_bindings();
        }
        r
    }

    /// Dock-Bereich dieses Formulars, der das Formular `name` zeigt.
    fn docked_node(&self, name: &str) -> Option<usize> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let want = stem(name);
        self.docked
            .iter()
            .find(|d| stem(&d.form.name) == want)
            .map(|d| d.node)
    }

    /// R2c (BUG-058): Ist der Dock-Bereich mit dem Formular `name` sichtbar? `None`, wenn
    /// kein Dock-Bereich dieses Formulars es zeigt.
    pub fn docked_shown(&self, name: &str) -> Option<bool> {
        self.docked_node(name).map(|i| self.nodes[i].visible)
    }

    /// BUG-141 (Diagnose, `jam-theme preview --hide`): das erste Element namens `name` (auch
    /// in eingebetteten Formularen) verbergen; `false`, wenn es keines gibt.
    pub fn hide_element(&mut self, name: &str) -> bool {
        if let Some(k) = self.local_index(name) {
            self.nodes[k].static_visible = false;
            self.vis_override.remove(&k);
            self.refresh_bindings();
            return true;
        }
        let mut found = false;
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            if !found {
                found = d.form.hide_element(name);
            }
        }
        if found {
            self.refresh_bindings();
        }
        found
    }

    /// BUG-142: Ist das Fenster maximiert (`WindowState` = `wsMaximized`)? Vom Start an
    /// `wsNormal`, bis der Player etwas anderes meldet.
    pub fn is_maximized(&self) -> bool {
        self.window_state == "wsMaximized"
    }

    /// `WindowState`, wie Skripte es lesen (`wsNormal`/`wsMaximized`).
    pub fn window_state_name(&self) -> &'static str {
        self.window_state
    }

    /// BUG-137 (`skin-kompatibilitaet.md` §3): Zustand des Fensters für `Get('WindowState')`
    /// (`wsMaximized` bzw. `wsNormal`); gilt auch für eingebettete Formulare.
    pub fn set_window_state(&mut self, maximized: bool) {
        self.window_state = if maximized { "wsMaximized" } else { "wsNormal" };
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.set_window_state(maximized);
        }
    }

    /// BUG-137: Von einem Skript gewünschte Größe des Fensters dieses Formulars (Breite,
    /// Höhe; je `None` = unverändert), abgeholt; auch aus eingebetteten Formularen (dann gilt
    /// sie für ihr Fenster nicht). Der Wert 1 heißt „Mindestgröße“ (§3 Nr. 4).
    pub fn take_size_request(&mut self) -> Option<(Option<u32>, Option<u32>)> {
        self.size_request.take()
    }

    /// BUG-137: Größenwunsch für das Fenster dieses Formulars eintragen (aus dem Skript eines
    /// anderen Fensters, `FindObject('AIMPMainForm').Set('Height', 1)`); 1 = Mindestgröße.
    pub fn request_size(&mut self, w: Option<u32>, h: Option<u32>) {
        let r = self.size_request.get_or_insert((None, None));
        if w.is_some() {
            r.0 = w;
        }
        if h.is_some() {
            r.1 = h;
        }
    }

    /// Liegt eine Größenanfrage vor?
    pub fn has_size_request(&self) -> bool {
        self.size_request.is_some()
    }

    /// BUG-137 (§3): Darf das eingebettete Formular `name` nicht abgedockt werden? Der
    /// Dock-Bereich hat `Restriction` = `NoUndocking` (per Skript gesetzt oder im Layout).
    pub fn undock_restricted(&self, name: &str) -> bool {
        self.docked_node(name).is_some_and(|i| {
            props::value(&self.nodes[i].properties, "Restriction")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("NoUndocking"))
        })
    }

    /// R2c (BUG-058): Dock-Bereich mit dem Formular `name` zeigen bzw. verbergen; liefert die
    /// bisherige Sichtbarkeit (`None` ohne Dock-Bereich).
    pub fn set_docked_shown(&mut self, name: &str, shown: bool) -> Option<bool> {
        let node = self.docked_node(name)?;
        let was = self.nodes[node].visible;
        self.vis_override.insert(node, shown);
        // BUG-082: mit dem Bereich verborgene Elternbereiche wieder nach ihren Bindings
        if shown {
            for a in self.undock_hidden.remove(&node).unwrap_or_default() {
                self.vis_override.remove(&a);
            }
        }
        self.refresh_bindings();
        Some(was)
    }

    /// R2c (BUG-058): Platz des Dock-Bereichs mit dem Formular `name` im letzten Layout in der
    /// Richtung, in der er das Fenster füllt: (Breite, 0) bei `laLeft`/`laRight`, (0, Höhe)
    /// bei `laTop`/`laBottom` und `laClient` (Fenster klappen nach unten auf)
    /// [UNBESTÄTIGT, Rückfrage 500].
    pub fn docked_extent(&self, name: &str) -> Option<(u32, u32)> {
        let i = self.docked_node(name)?;
        let r = self.nodes[i].rect;
        let (w, h) = (r.w.max(0) as u32, r.h.max(0) as u32);
        Some(if self.docked_folds_horizontally(i) {
            (w, 0)
        } else {
            (0, h)
        })
    }

    /// R2c: wie [`Form::docked_extent`] aus der Startgröße des eingebetteten Formulars (wenn
    /// der Dock-Bereich noch nie sichtbar angeordnet war).
    pub fn docked_initial_extent(&self, name: &str) -> Option<(u32, u32)> {
        let i = self.docked_node(name)?;
        let (w, h) = self
            .docked
            .iter()
            .find(|d| d.node == i)?
            .form
            .initial_size();
        Some(if self.docked_folds_horizontally(i) {
            (w, 0)
        } else {
            (0, h)
        })
    }

    /// D0a/D0d (BUG-061, BUG-074): Liegt neben dem Dock-Bereich mit dem Formular `name` (im
    /// letzten Layout) ein sichtbarer Nachbarbereich – links oder rechts, also mit
    /// überlappender Höhe? Geprüft werden die Geschwister des Bereichs und seiner Vorfahren;
    /// schmale Streifen (unter [`SIDE_NEIGHBOR_MIN_W`] Pixel breit, etwa Ränder) zählen nicht
    /// [UNBESTÄTIGT, Rückfrage 513]. Mit Nachbar behält das Fenster beim Abdocken seine Größe
    /// und der Nachbar nimmt den Platz ein (M5); ohne Nachbar verliert es die Höhe (Messa).
    pub fn docked_beside_neighbor(&self, name: &str) -> Option<bool> {
        let site = self.docked_node(name)?;
        Some(self.beside_slot(site).is_some())
    }

    /// BUG-095: Spalte des Dock-Bereichs `site` neben einem Nachbarbereich – der Bereich selbst
    /// oder der Vorfahr, dessen Geschwister links oder rechts daneben liegt (wie
    /// [`Form::docked_beside_neighbor`]); `None` ohne Nachbar. Alles zwischen `site` und der
    /// Spalte liegt über oder unter dem Bereich und gehört zu ihm.
    fn beside_slot(&self, site: usize) -> Option<usize> {
        let r = self.nodes[site].rect;
        let mut cur = site;
        while let Some(p) = self.nodes[cur].parent {
            let beside = self.nodes[p].items.iter().any(|&k| {
                let n = &self.nodes[k];
                k != cur
                    && n.visible
                    && n.rect.w >= SIDE_NEIGHBOR_MIN_W
                    && n.rect.h > 0
                    && n.rect.y < r.bottom()
                    && r.y < n.rect.bottom()
                    && (n.rect.right() <= r.x || n.rect.x >= r.right())
            });
            if beside {
                return Some(cur);
            }
            cur = p;
        }
        None
    }

    /// D0a (BUG-061): wie [`Form::undock`], dazu wird der leere Dock-Bereich verborgen, damit
    /// er weder Platz noch Mindestgröße beansprucht; [`Form::dock`] mit
    /// [`Form::set_docked_shown`] zeigt ihn wieder.
    pub fn undock_hiding_site(&mut self, form: &str) -> bool {
        let node = self.docked_node(form);
        // BUG-095: Spalte neben dem Nachbarn, im Layout vor dem Abdocken bestimmt
        let slot = node.and_then(|i| self.beside_slot(i));
        if !self.undock_only(form) {
            return false;
        }
        if let (Some(i), Some(slot)) = (node, slot) {
            // BUG-095 (M5, Antwort 536): Liegt ein Nachbar daneben, wird die ganze Spalte des
            // Bereichs verborgen – auch Behälter mit Bild, Knöpfen, fester Größe, Seiten einer
            // `LayoutTabbedGroup` oder per Binding gesteuerter Sichtbarkeit –, damit der Nachbar
            // den Platz bekommt. Andocken ([`Form::set_docked_shown`]) gibt sie zurück.
            self.vis_override.insert(i, false);
            let mut hidden = Vec::new();
            let mut cur = i;
            while cur != slot {
                let Some(p) = self.nodes[cur].parent else {
                    break;
                };
                self.vis_override.insert(p, false);
                hidden.push(p);
                cur = p;
            }
            self.refresh_bindings();
            self.undock_hidden.insert(i, hidden);
        } else if let Some(i) = node {
            self.vis_override.insert(i, false);
            self.refresh_bindings();
            // BUG-082 (M5): Elternbereiche, die dadurch leer sind und nichts zeigen, ebenfalls
            // verbergen – sonst bliebe dort eine durchsichtige Fläche
            let mut hidden = Vec::new();
            let mut cur = self.nodes[i].parent;
            while let Some(c) = cur {
                let n = &self.nodes[c];
                if n.parent.is_none()
                    || !n.visible
                    || n.texture.is_some()
                    || !n.controls.is_empty()
                    || n.items.iter().any(|&k| self.nodes[k].visible)
                {
                    break;
                }
                self.vis_override.insert(c, false);
                hidden.push(c);
                cur = n.parent;
            }
            if !hidden.is_empty() {
                self.refresh_bindings();
            }
            self.undock_hidden.insert(i, hidden);
        }
        self.relayout();
        true
    }

    /// BUG-082: Wurde Objekt `k` beim Abdocken verborgen (Dock-Bereich oder leerer
    /// Elternbereich) und ist es noch verborgen?
    fn hidden_by_undock(&self, k: usize) -> bool {
        !self.nodes[k].visible
            && self
                .undock_hidden
                .iter()
                .any(|(&site, list)| site == k || list.contains(&k))
    }

    fn docked_folds_horizontally(&self, i: usize) -> bool {
        matches!(
            self.nodes[i].background.unwrap_or_default().alignment,
            Alignment::Left | Alignment::Right
        )
    }

    /// Mindestgröße im angedockten Zustand (§7.12 v0.12): `Docked` = 1, §7.5 vollständig
    /// angewandt. Angeordnet wird in der jeweils aktuellen Mindestgröße, bis sie sich nicht
    /// mehr ändert (höchstens [`MAX_LAYOUT_PASSES`] Runden) [UNBESTÄTIGT, Rückfrage 59].
    fn docked_min_size(&mut self) -> (i32, i32) {
        self.refresh_bindings();
        let mut size = self.min_size();
        for _ in 0..MAX_LAYOUT_PASSES {
            self.layout(size);
            let next = self.min_size();
            if next == size {
                break;
            }
            size = next;
        }
        let (w, h) = self.preferred_size(0);
        (w.max(0), h.max(0))
    }

    /// Sprache des Players für `@Lng:N;` (`skin-text.md` §1.1), Vorgabe `english`; gilt auch
    /// für eingebettete Formulare.
    pub fn set_language(&mut self, language: &str) {
        self.localization.set_language(language);
        for d in &mut self.docked {
            d.form.set_language(language);
        }
    }

    /// Text und Textschatten zeichnen oder weglassen (`skin-text.md` §7 v0.3, `--no-text`);
    /// gilt auch für eingebettete Formulare. Alles andere, auch [`Form::texts`] und
    /// [`Form::dump_rects`], bleibt unverändert.
    pub fn set_text_enabled(&mut self, enabled: bool) {
        self.text_enabled = enabled;
        for d in &mut self.docked {
            d.form.set_text_enabled(enabled);
        }
    }

    /// Wird Text gezeichnet?
    pub fn text_enabled(&self) -> bool {
        self.text_enabled
    }

    /// Sprachtabellen.
    pub fn localization(&self) -> &Localization {
        &self.localization
    }

    /// Schriften des Skins.
    pub fn fonts(&self) -> &FontDb {
        &self.fonts
    }

    /// Ist dieses Formular in einen Dock-Bereich eingebettet?
    pub fn is_embedded(&self) -> bool {
        self.embedded
    }

    /// Quellen in anderen Formularen (§7.9): Werden Objekte gebraucht, die es hier nicht gibt,
    /// werden die übrigen Formulare in Schema-Reihenfolge im Ruhezustand berechnet (Layout in
    /// ihrer Mindestgröße), bis alle gefunden sind.
    fn load_foreign(&mut self, skin: &Skin, schema: &Element, ctx: &mut LoadCtx) {
        let mut missing: Vec<String> = Vec::new();
        for n in &self.nodes {
            for b in &n.bindings {
                if !self.resolves_locally(&b.source, &b.source_pin) {
                    missing.push(b.source.to_ascii_lowercase());
                }
            }
        }
        missing.sort();
        missing.dedup();
        if missing.is_empty() {
            return;
        }
        // H5c (Antwort 451 Nr. 2, §7.5 formularübergreifend): zuerst die eigenen
        // eingebetteten Formulare (laufend aktuell), dann die Formulare, in die dieses
        // eingebettet wird (sie werden gerade geladen und fehlten bisher wegen des Zyklenschutzes)
        let docked: Vec<ForeignObject> = self
            .docked
            .iter()
            .flat_map(|d| d.form.named_objects())
            .collect();
        if self.adopt_objects(&docked, &mut missing) {
            // die Objekte hängen von diesem Ladeweg ab (nicht zwischenspeichern)
            ctx.skips += 1;
        }
        for objects in ctx.parents.iter().rev() {
            if self.adopt_objects(objects, &mut missing) {
                ctx.skips += 1;
            }
        }
        if missing.is_empty() {
            return;
        }
        let mut names: Vec<String> = schema
            .children_named("forms")
            .flat_map(|f| f.children_named("form"))
            .filter_map(|f| f.get_attr("name"))
            .map(str::to_owned)
            .collect();
        // H5c: Layout-Dokumente, die das Schema nicht als Formular nennt, zuletzt [UNBESTÄTIGT]
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let listed: std::collections::HashSet<String> = names.iter().map(|n| stem(n)).collect();
        names.extend(
            skin.resources
                .iter()
                .filter(|r| r.kind == ResourceKind::Layout)
                .map(|r| r.name.clone())
                .filter(|n| {
                    let k = stem(n);
                    k != "schema" && k != stem(&self.name) && !listed.contains(&k)
                }),
        );
        for fname in names {
            if missing.is_empty() {
                break;
            }
            let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
            if ctx.visited.iter().any(|v| stem(v) == stem(&fname)) {
                ctx.skips += 1;
                continue;
            }
            // BUG-003: jedes Formular höchstens einmal je Ladevorgang berechnen
            let key = stem(&fname);
            if !ctx.rest.contains_key(&key) {
                let rest = Form::load_with(skin, &fname, ctx).ok().map(RestForm::of);
                ctx.rest.insert(key.clone(), rest);
            }
            let Some(Some(rest)) = ctx.rest.get(&key) else {
                continue;
            };
            let mut found = false;
            for o in &rest.objects {
                let lc = o.name.to_ascii_lowercase();
                if let Some(k) = missing.iter().position(|m| *m == lc) {
                    missing.remove(k);
                    found = true;
                    self.foreign.push(o.clone());
                }
            }
            if found {
                self.warnings.extend(rest.unstable.iter().cloned());
            }
        }
    }

    /// Benannte Objekte dieses Formulars mit ihrer jetzigen Sichtbarkeit, dazu die schon
    /// übernommenen Objekte anderer Formulare (H5c).
    fn named_objects(&self) -> Vec<ForeignObject> {
        self.nodes
            .iter()
            .filter_map(|n| {
                Some(ForeignObject {
                    form: self.name.clone(),
                    name: n.name.clone()?,
                    class: n.class_or_link().to_owned(),
                    visible: n.visible,
                })
            })
            .chain(self.foreign.iter().cloned())
            .collect()
    }

    /// Übernimmt aus `objects` die Objekte, deren Namen in `missing` stehen (und streicht sie
    /// dort). Liefert, ob eines übernommen wurde (H5c).
    fn adopt_objects(&mut self, objects: &[ForeignObject], missing: &mut Vec<String>) -> bool {
        let mut found = false;
        for o in objects {
            let lc = o.name.to_ascii_lowercase();
            if let Some(k) = missing.iter().position(|m| *m == lc) {
                missing.remove(k);
                self.foreign.push(o.clone());
                found = true;
            }
        }
        found
    }

    /// Gibt die jetzige Sichtbarkeit der eigenen Objekte an eingebettete Formulare weiter,
    /// die sie als Quelle haben (H5c, Antwort 451 Nr. 2); geänderte werden neu ausgewertet.
    fn sync_docked_sources(&mut self) {
        let mut docked = std::mem::take(&mut self.docked);
        for d in &mut docked {
            let mut changed = false;
            for o in &mut d.form.foreign {
                if !o.form.eq_ignore_ascii_case(&self.name) {
                    continue;
                }
                if let Some(k) = self.local_index(&o.name) {
                    let v = self.nodes[k].visible;
                    changed |= o.visible != v;
                    o.visible = v;
                }
            }
            if changed {
                d.form.refresh_bindings();
            }
        }
        self.docked = docked;
    }

    /// Lässt sich die Quelle ohne andere Formulare auflösen?
    fn resolves_locally(&self, source: &str, pin: &str) -> bool {
        self.skin_provider(source).is_some()
            || self.pin_source.builtin(source, pin).is_some()
            || self
                .form_names
                .iter()
                .any(|f| f.eq_ignore_ascii_case(source))
            || self.local_index(source).is_some()
            || ((pin.eq_ignore_ascii_case("Visible") || pin.eq_ignore_ascii_case("Docked"))
                && self.docked.iter().any(|d| {
                    jam_skin_format::strip_extension(&d.form.name)
                        .eq_ignore_ascii_case(jam_skin_format::strip_extension(source))
                }))
    }

    /// Provider des Skins für eine Quelle bzw. `FindObject`: Hat ein Element des Formulars
    /// denselben Namen, gilt das Element (`skin-script-runtime.md` v0.4 §2.1), also `None`.
    fn skin_provider(&self, name: &str) -> Option<&SkinProvider> {
        if self.local_index(name).is_some() {
            return None;
        }
        self.providers.get(name)
    }

    fn local_index(&self, source: &str) -> Option<usize> {
        let key = source.to_ascii_lowercase();
        self.name_index
            .get(&key)
            // BUG-026: verknüpfte Listen heißen in Bindings auch nach ihrem
            // `link` (`Playlist.Viewport`, `Playlist.QuickSearch`; Katalog Abschnitt B:
            // `Playlist`, `MLTable` sind keine Skin-Objekte)
            .or_else(|| self.link_index.get(&key))
            .copied()
    }

    /// Baut die Namenstabellen für [`Form::local_index`] (H5c).
    fn index_names(&mut self) {
        self.name_index.clear();
        self.link_index.clear();
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(x) = &n.name {
                self.name_index.entry(x.to_ascii_lowercase()).or_insert(i);
            }
            if let Some(l) = &n.link {
                self.link_index.entry(l.to_ascii_lowercase()).or_insert(i);
            }
        }
    }

    fn foreign_object(&self, source: &str) -> Option<&ForeignObject> {
        self.foreign
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(source))
    }

    /// Objekte anderer Formulare, die als Quelle dienen (§7.9).
    pub fn foreign_objects(&self) -> &[ForeignObject] {
        &self.foreign
    }

    /// Klasse eines Objekts (dieses oder anderes Formular), falls `source` ein Objekt ist;
    /// verknüpfte Listen ohne Klasse liefern ihren `link`-Namen (`skin-data-providers.md`
    /// v0.14 §10: `link:Playlist`).
    fn object_class(&self, source: &str) -> Option<&str> {
        match self.local_index(source) {
            Some(k) => Some(self.nodes[k].class_or_link()),
            None => self.foreign_object(source).map(|f| f.class.as_str()),
        }
    }

    /// Ressourcen-Verzeichnis des Skins.
    pub fn resources(&self) -> &Resources {
        &self.resources
    }

    /// Ändert das Ressourcen-Verzeichnis zur Laufzeit (`skin-resources.md` §7). Die Änderung
    /// wirkt beim nächsten [`Form::layout`] bzw. [`Form::render`]; neu verwendete Bilder werden
    /// aus `skin` nachgeladen.
    pub fn update_resources(&mut self, skin: &Skin, f: impl FnOnce(&mut Resources)) {
        self.resources.begin_update();
        f(&mut self.resources);
        self.resources.end_update();
        self.warnings.extend(self.resources.check());
        self.preload_images(skin, &ResourceIndex::new(skin), &mut ImageCache::new());
    }

    /// Provider des Skins.
    pub fn providers(&self) -> &SkinProviders {
        &self.providers
    }

    /// Wert einer Quelle `source.pin` mit den aktuellen Sichtbarkeiten (Provider des Skins,
    /// eingebaute Quellen, Formulare, Objekte); `None`, wenn nicht angeboten.
    pub fn pin_value(&self, source: &str, pin: &str) -> Option<ExprValue> {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        self.source_value(source, pin, &snapshot)
    }

    /// Anzeigewert `Quelle.Pin` (Text für `DisplayValue`, `skin-text.md` §1.2), falls die
    /// Quelle einen anbietet.
    pub fn pin_display(&self, source: &str, pin: &str) -> Option<TextValue> {
        self.pin_source
            .display_value(source, self.object_class(source), pin)
    }

    /// Ändert Provider des Skins; danach werden die Bindings neu ausgewertet
    /// ([`Form::refresh_bindings`]).
    pub fn update_providers(&mut self, f: impl FnOnce(&mut SkinProviders)) {
        f(&mut self.providers);
        self.refresh_bindings();
    }

    /// Wertet die Bindings auf `Visibility` ohne Layout aus (`skin-layout.md` §7.2, §7.5):
    /// `AutoHide` wird zurückgesetzt, Bindings mit Objekten als Quelle werden wiederholt
    /// ausgewertet, bis sich nichts mehr ändert (höchstens [`MAX_LAYOUT_PASSES`] Durchläufe).
    pub fn refresh_bindings(&mut self) {
        self.release_held_counters();
        for n in &mut self.nodes {
            n.auto_hidden = false;
        }
        for _ in 0..MAX_LAYOUT_PASSES {
            if !self.update_visibility() {
                break;
            }
        }
        self.sync_docked_sources();
    }

    /// Ersetzt die eingebauten Quellen (Vorgabe: [`RestState`]) und wertet die Bindings neu
    /// aus.
    /// Gilt auch für eingebettete Formulare (Testversion T2).
    pub fn set_pin_source(&mut self, source: Arc<dyn PinSource>) {
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.set_pin_source(source.clone());
        }
        self.pin_source = source;
        self.refresh_bindings();
    }

    /// Setzt die Aktions-Schnittstelle des Players (`Execute` an Aktionen aus Skripten und
    /// Eingabeereignissen); gilt auch für eingebettete Formulare.
    pub fn set_action_handler(&mut self, handler: Arc<dyn ActionHandler>) {
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.set_action_handler(handler.clone());
        }
        self.actions = Some(handler);
    }

    /// Führt die Aktion `name` aus (`ac…`): Protokoll, dann Weitergabe an die
    /// Aktions-Schnittstelle. Liefert deren Ergebnis (`false` ohne Schnittstelle).
    pub fn execute_action(&mut self, name: &str) -> bool {
        let done = self.actions.as_ref().is_some_and(|a| a.execute(name));
        let how = if self.actions.is_none() {
            " (ohne Aktions-Schnittstelle)"
        } else if done {
            ""
        } else {
            " (nicht ausgeführt)"
        };
        self.scripts_log(format!("Aktion „{name}“ ausgeführt{how}"));
        done
    }

    /// Bettet ein abgedocktes Formular wieder in seinen Dock-Bereich ein (Skript `Dock`,
    /// `skin-layout.md` §7.12) und ordnet neu an. `false`, wenn es kein abgedocktes Formular
    /// dieses Namens gibt.
    pub fn dock(&mut self, form: &str) -> bool {
        let ok = self.dock_only(form);
        if ok {
            self.relayout();
        }
        ok
    }

    fn dock_only(&mut self, form: &str) -> bool {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let Some(k) = self
            .undocked
            .iter()
            .position(|d| stem(&d.form.name) == stem(form))
        else {
            return false;
        };
        let mut d = self.undocked.remove(k);
        d.form.embedded = true;
        self.docked.push(d);
        self.docked.sort_by_key(|d| d.node);
        true
    }

    /// Löst ein eingebettetes Formular aus seinem Dock-Bereich (Skript `Undock`, §7.12): Der
    /// Bereich ist danach leer (Wunschgröße wieder `SizeMinimal`), `<Formular>.Docked` und
    /// `.Visible` gelten nicht mehr als 1. Danach wird neu angeordnet. `false`, wenn das
    /// Formular nicht eingebettet ist.
    pub fn undock(&mut self, form: &str) -> bool {
        let ok = self.undock_only(form);
        if ok {
            self.relayout();
        }
        ok
    }

    fn undock_only(&mut self, form: &str) -> bool {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let Some(k) = self
            .docked
            .iter()
            .position(|d| stem(&d.form.name) == stem(form))
        else {
            return false;
        };
        let mut d = self.docked.remove(k);
        // Antwort 570: Fenstergröße = Dock-Bereich + ContentExtends aus dem letzten fertigen
        // Layout (ein Skript dockt während des Layouts nach dem Wechsel ab: in der Referenz
        // gilt der Dock-Bereich des vorigen Layouts, Charm Modern 478×524 → 496×542)
        if d.undock_rect.is_none() {
            let r = self.nodes[d.node].rect;
            let [l, t, rr, b] = self.content_extends(d.node);
            d.undock_rect =
                (!r.is_empty()).then(|| Rect::new(r.x - l, r.y - t, r.w + l + rr, r.h + t + b));
        }
        d.form.embedded = false;
        self.undocked.push(d);
        true
    }

    /// BUG-137 Teil 2 (Antwort 570): Größe des eigenen Fensters eines abgedockten Formulars –
    /// Rechteck des Dock-Bereichs beim Abdocken plus seine `ContentExtends` (Charm: 478×524 +
    /// 9 je Seite = 496×542), mindestens die Mindestgröße des Formulars; ohne bekanntes
    /// Rechteck die Anfangsgröße. `None`, wenn das Formular nicht abgedockt ist.
    pub fn undocked_window_size(&self, form: &str) -> Option<(u32, u32)> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let d = self
            .undocked
            .iter()
            .find(|d| stem(&d.form.name) == stem(form))?;
        let f = &d.form;
        let min = f.min_size();
        Some(match d.undock_rect {
            Some(r) => {
                let w = (r.w.max(1) as u32).max(min.0);
                let h = (r.h.max(1) as u32).max(min.1);
                let (mw, mh) = f.max_size();
                (
                    mw.map_or(w, |m| w.min(m.max(min.0))),
                    mh.map_or(h, |m| h.min(m.max(min.1))),
                )
            }
            None => f.initial_size(),
        })
    }

    /// Namen der abgedockten Formulare.
    pub fn undocked_form_names(&self) -> Vec<&str> {
        self.undocked.iter().map(|d| d.form.name()).collect()
    }

    /// Abgedocktes Formular `form` (eigenes Fenster, U6).
    pub fn undocked_form(&self, form: &str) -> Option<&Form> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        self.undocked
            .iter()
            .find(|d| stem(&d.form.name) == stem(form))
            .map(|d| &*d.form)
    }

    /// Wie [`Form::undocked_form`], veränderbar.
    pub fn undocked_form_mut(&mut self, form: &str) -> Option<&mut Form> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        self.undocked
            .iter_mut()
            .find(|d| stem(&d.form.name) == stem(form))
            .map(|d| &mut *d.form)
    }

    /// Rechteck des Dock-Bereichs, in dem das Formular `form` eingebettet ist (letztes Layout,
    /// U6).
    pub fn docked_form_rect(&self, form: &str) -> Option<Rect> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        self.docked
            .iter()
            .find(|d| stem(&d.form.name) == stem(form))
            .map(|d| self.nodes[d.node].rect)
            // N7: auch tiefer eingebettet (gleiche Fensterkoordinaten)
            .or_else(|| {
                self.docked
                    .iter()
                    .find_map(|d| d.form.docked_form_rect(form))
            })
    }

    /// Bindings und Layout neu berechnen (nach Änderungen durch Skripte oder Ereignisse), mit
    /// dem Wurzel-Rechteck des letzten Layouts; ohne Layout nur die Bindings.
    fn relayout(&mut self) {
        match self.last_root {
            Some(root) => self.layout_in(root),
            None => self.refresh_bindings(),
        }
    }

    /// Bindings und Layout dieses Formulars neu berechnen, ohne Skripte und ohne eingebettete
    /// Formulare (Neuberechnung nach `Set`, bzw. nach `EndUpdate`).
    fn recompute(&mut self) {
        self.refresh_bindings();
        let Some(root) = self.last_root else {
            return;
        };
        for _ in 0..MAX_LAYOUT_PASSES {
            self.layout_node(0, root);
            let mut changed = self.apply_auto_hide();
            changed |= self.update_visibility();
            if !changed {
                break;
            }
        }
        self.layout_node(0, root);
    }

    /// Eingebaute Quellen.
    pub fn pin_source(&self) -> &Arc<dyn PinSource> {
        &self.pin_source
    }

    /// Wert eines Pins. Reihenfolge: Provider des Skins, eingebaute Quellen, Formulare, Objekte
    /// des Formulars (`Visibility` aus der Engine, §7.5; sonst [`PinSource::object_pin`])
    /// [UNBESTÄTIGT, Rückfragen 48 und 50: Vorrang bei Namensgleichheit].
    fn source_value(&self, source: &str, pin: &str, snapshot: &[bool]) -> Option<ExprValue> {
        if let Some(p) = self.skin_provider(source) {
            if let Some(v) = self.provider_output(p, pin, snapshot, 0) {
                return Some(v);
            }
        }
        self.source_value_after_providers(source, pin, snapshot)
    }

    /// [`Form::source_value`] ohne die Provider des Skins.
    fn source_value_after_providers(
        &self,
        source: &str,
        pin: &str,
        snapshot: &[bool],
    ) -> Option<ExprValue> {
        if let Some(v) = self.pin_source.builtin(source, pin) {
            return Some(v);
        }
        // Schnellsuche (V4): `Text`, `Focused`, `Cancel` des Suchfelds
        if let Some(v) = self.search_pin(source, pin) {
            return Some(v);
        }
        // Bildlaufleisten eines `LayoutScrollView` (V5, Antwort 212)
        if let Some(v) = self.scroll_view_pin(source, pin) {
            return Some(v);
        }
        // §7.12, `skin-data-providers.md` §10 v0.6: Formulare in sichtbaren Dock-Bereichen
        // (und ein eingebettetes Formular selbst) gelten als sichtbar
        // v0.10: `Docked` ebenso (`skin-data-providers.md` §10 v0.7); sonst 0 aus der Tabelle
        if pin.eq_ignore_ascii_case("Visible") || pin.eq_ignore_ascii_case("Docked") {
            let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
            let shown = (self.embedded && stem(&self.name) == stem(source))
                || self
                    .docked
                    .iter()
                    .any(|d| snapshot[d.node] && stem(&d.form.name) == stem(source));
            if shown {
                return Some(ExprValue::Int(1));
            }
            // H5d: ein eingebettetes Formular mit ausgeblendetem Dock-Bereich ist unsichtbar
            // (sonst gälte der Ruhezustand, für `PlaylistFrame` 1)
            if pin.eq_ignore_ascii_case("Visible")
                && self
                    .docked
                    .iter()
                    .any(|d| stem(&d.form.name) == stem(source))
            {
                return Some(ExprValue::Int(0));
            }
        }
        if self
            .form_names
            .iter()
            .any(|f| f.eq_ignore_ascii_case(source))
        {
            if let Some(v) = self.pin_source.form_pin(source, pin) {
                return Some(v);
            }
        }
        // `skin-data-providers.md` §10 v0.15: Aktions-Pins liefern ihre Verfügbarkeit (1/0)
        let action = |class: Option<&str>| {
            self.pin_source
                .action_pin(source, pin, class)
                .map(|a| ExprValue::Int(i64::from(a)))
        };
        // H5c: per Klick geschriebene Pins (`ActivePage` …)
        if let Some(v) = self
            .local_index(source)
            .and_then(|k| self.written_pin(k, pin, snapshot))
        {
            return Some(v);
        }
        let visible = match self.local_index(source) {
            Some(k) => snapshot[k],
            // §7.9: Objekt eines anderen Formulars, im Ruhezustand jenes Formulars
            None => match self.foreign_object(source) {
                // H5c: Objekte eingebetteter Formulare mit ihrer jetzigen Sichtbarkeit
                Some(f) => self
                    .docked
                    .iter()
                    .find(|d| d.form.name.eq_ignore_ascii_case(&f.form))
                    .and_then(|d| d.form.find_ci(&f.name))
                    .map_or(f.visible, |n| n.visible),
                None => return action(None),
            },
        };
        if pin.eq_ignore_ascii_case("Visibility") {
            return Some(ExprValue::Int(i64::from(visible)));
        }
        // `skin-data-providers.md` §10 v0.8: Suchfeld im Ruhezustand leer (als Zahl 0)
        if pin.eq_ignore_ascii_case("Text")
            && self
                .object_class(source)
                .is_some_and(|c| c.eq_ignore_ascii_case("SearchEdit"))
        {
            return Some(ExprValue::Text(String::new()));
        }
        // `AnimationFrameIndex` eines Animators (§2.2, T6)
        if pin.eq_ignore_ascii_case("AnimationFrameIndex") {
            if let Some(k) = self.local_index(source).filter(|&k| {
                self.nodes[k].kind == NodeKind::Control
                    && self.nodes[k].class.eq_ignore_ascii_case("Animator")
            }) {
                return Some(ExprValue::Int(i64::from(self.animator_frame(k))));
            }
        }
        // `Playlist.Viewport` aus Inhalts- und Listenhöhe (T4); `Scrolling` ist der alte Name
        // (`skin-migration.md` §4.6), den Skins der Stichprobe noch benutzen (BUG-026)
        if is_viewport_pin(pin) {
            if let Some(k) = self.local_index(source).filter(|&k| self.is_playlist(k)) {
                if self.pin_source.playlist().is_some() {
                    return Some(ExprValue::Int(self.playlist_viewport(k)));
                }
            }
        }
        // F6b (BUG-040): `MLTable`/`MLGroupingTree` `.Viewport`/`Scrolling`/`ScrollBarVert`:
        // 1, wenn nicht alle Zeilen passen (die Leiste des Skins wird gezeigt)
        if is_viewport_pin(pin) || pin.eq_ignore_ascii_case("ScrollBarVert") {
            if let Some(k) = self
                .local_index(source)
                .filter(|&k| self.is_library_list(k))
            {
                let more = self
                    .library_list_metrics(k)
                    .is_some_and(|(len, vis, _, _)| len > vis);
                return Some(ExprValue::Int(i64::from(more)));
            }
        }
        self.pin_source
            .object_pin(source, self.object_class(source), pin)
            .or_else(|| action(self.object_class(source)))
    }

    /// Ausgang eines Providers des Skins (`skin-data-providers.md` §9, §9.1 v0.12). Eingänge
    /// werden rekursiv aufgelöst, also in Abhängigkeitsreihenfolge; Provider in einem Zyklus
    /// liefern keinen Wert (Warnung beim Laden, [`SkinProviders::from_schema`]). `depth`
    /// begrenzt die Tiefe zusätzlich.
    fn provider_output(
        &self,
        p: &SkinProvider,
        pin: &str,
        snapshot: &[bool],
        depth: usize,
    ) -> Option<ExprValue> {
        if p.cyclic || depth > MAX_PROVIDER_DEPTH {
            return None;
        }
        // Verzögerer mit Zeittakt (T6): der gemeldete Wert
        if let Some(v) = self.delayed_output(p, pin) {
            return Some(v);
        }
        let mut input = |name: &str| self.provider_input(p, name, snapshot, depth);
        SkinProviders::output(p, pin, &mut input)
    }

    /// Wert des Eingangs `name` eines Providers (unbelegt: 0 bzw. leerer Text, §9.1).
    fn provider_input(
        &self,
        p: &SkinProvider,
        name: &str,
        snapshot: &[bool],
        depth: usize,
    ) -> Option<ExprValue> {
        let text_inputs = matches!(p.state, ProviderState::Concatenator);
        match p.input(name) {
            None if text_inputs => Some(ExprValue::Text(String::new())),
            None => Some(ExprValue::Int(0)),
            Some(b) => {
                // BUG-131: `TextFormat` – Vorlage auf den Anzeigewert der Quelle
                if let Some(fmt) = &b.text_format {
                    if let Some(tv) = self.pin_source.display_value(
                        &b.source,
                        self.object_class(&b.source),
                        &b.source_pin,
                    ) {
                        return Some(ExprValue::Text(crate::template::render(fmt, &tv)));
                    }
                }
                let v = match self.skin_provider(&b.source) {
                    Some(q) => self
                        .provider_output(q, &b.source_pin, snapshot, depth + 1)
                        .or_else(|| {
                            self.source_value_after_providers(&b.source, &b.source_pin, snapshot)
                        }),
                    None => self.source_value_after_providers(&b.source, &b.source_pin, snapshot),
                };
                // Textquellen (Ruhewerte für Textanzeigen, `skin-text.md` §1.2) als Text,
                // z. B. für `%TextValueN` [UNBESTÄTIGT, Rückfrage 74 c]
                let v = v.or_else(|| {
                    self.pin_source
                        .display_value(&b.source, self.object_class(&b.source), &b.source_pin)
                        .map(|t| ExprValue::Text(t.display()))
                });
                v.map(|v| b.apply(v))
            }
        }
    }

    /// Ein Durchlauf der Bindings auf `Visibility` mit den Sichtbarkeiten vor dem Durchlauf.
    /// Quellen, die noch nicht angeboten werden, lassen das Objekt sichtbar (Übergangslösung
    /// §7.2); mehrere Bindings müssen alle ≠ 0 sein [UNBESTÄTIGT, Rückfrage 38].
    /// Liefert, ob sich eine Sichtbarkeit geändert hat.
    /// N13 (Diagnose, `jam-theme layout`): warum Objekt `i` nach dem letzten Layout nicht zu
    /// sehen ist; `None` = sichtbar. Eigene Gründe vor [`HiddenReason::Parent`].
    pub fn hidden_reason(&self, i: usize) -> Option<HiddenReason> {
        let n = self.nodes.get(i)?;
        if n.visible {
            let mut p = n.parent;
            while let Some(k) = p {
                if !self.nodes[k].visible {
                    return Some(HiddenReason::Parent);
                }
                p = self.nodes[k].parent;
            }
            return None;
        }
        if n.auto_hidden {
            return Some(HiddenReason::AutoHide);
        }
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        let mut bound: Option<bool> = None;
        for b in &n.bindings {
            if b.target_pin.eq_ignore_ascii_case("Visibility") {
                if let Some(v) = self.source_value(&b.source, &b.source_pin, &snapshot) {
                    bound = Some(bound.unwrap_or(true) && b.apply(v).is_true());
                }
            }
        }
        let own = match (self.vis_override.get(&i), bound) {
            (Some(&v), _) => (v, HiddenReason::Override),
            (None, Some(v)) => (v, HiddenReason::Binding),
            (None, None) => (n.static_visible, HiddenReason::Property),
        };
        if !own.0 {
            return Some(own.1);
        }
        if self.scrollbar_not_needed(i, &snapshot) {
            return Some(HiddenReason::Scrollbar);
        }
        if n.parent.is_some_and(|p| self.is_tabbed_group(p)) {
            return Some(HiddenReason::TabbedPage);
        }
        Some(HiddenReason::Property)
    }

    fn update_visibility(&mut self) -> bool {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        let mut missing = Vec::new();
        // §7.5 Schritt 3 (v0.11): der Reihe nach in Dokumentreihenfolge; jedes Binding sieht
        // die schon aktualisierten Werte der vorher ausgewerteten Objekte
        let mut next = snapshot.clone();
        for (i, n) in self.nodes.iter().enumerate() {
            let mut result: Option<bool> = None;
            for b in &n.bindings {
                if !b.target_pin.eq_ignore_ascii_case("Visibility") {
                    continue;
                }
                match self.source_value(&b.source, &b.source_pin, &next) {
                    Some(v) => {
                        let v = b.apply(v);
                        result = Some(result.unwrap_or(true) && v.is_true());
                    }
                    None => missing.push(format!("{}.{}", b.source, b.source_pin)),
                }
            }
            next[i] = result.unwrap_or(n.static_visible) && !n.auto_hidden;
            // H5c: per Klick geschriebene Sichtbarkeit gilt vor den Bindings
            if let Some(&v) = self.vis_override.get(&i) {
                next[i] = v && !n.auto_hidden;
            }
            if next[i] && self.scrollbar_not_needed(i, &next) {
                next[i] = false;
            }
            // LayoutTabbedGroup (§7.6): eine Seite nach der ersten sichtbaren ist inaktiv; das
            // gilt sofort, damit spätere Bindings den Wert 0 sehen
            if let Some(p) = n.parent.filter(|&p| self.is_tabbed_group(p)) {
                let items = &self.nodes[p].items;
                if let Some(pos) = items.iter().position(|&c| c == i) {
                    if items[..pos].iter().any(|&c| next[c]) {
                        next[i] = false;
                    }
                }
            }
        }
        // LayoutTabbedGroup (§7.6): nur das erste sichtbare Kind bleibt sichtbar
        for (g, n) in self.nodes.iter().enumerate() {
            if !self.is_tabbed_group(g) {
                continue;
            }
            let mut active = false;
            for &c in &n.items {
                if next[c] {
                    if active {
                        next[c] = false;
                    }
                    active = true;
                }
            }
        }
        // Binding auf State an Hintergrundobjekten wählt das Einzelbild (§7.7); mehrere
        // Bindings: das letzte mit angebotener Quelle gilt [UNBESTÄTIGT, Rückfrage 51]
        let frames: Vec<Option<i64>> = self
            .nodes
            .iter()
            .map(|n| {
                // Hintergrundobjekte (§7.7) und Schaltflächen/Umschalter (§7.10)
                if n.kind != NodeKind::Background && !is_button_class(&n.class) {
                    return None;
                }
                n.bindings
                    .iter()
                    .rev()
                    .filter(|b| b.target_pin.eq_ignore_ascii_case("State"))
                    .find_map(|b| {
                        self.source_value(&b.source, &b.source_pin, &next)
                            .map(|v| b.apply(v).as_int())
                    })
            })
            .collect();
        let available: Vec<bool> = self
            .nodes
            .iter()
            .map(|n| self.node_available(n, &next))
            .collect();
        let mut changed = false;
        for (((n, v), f), a) in self.nodes.iter_mut().zip(next).zip(frames).zip(available) {
            changed |= n.visible != v;
            n.visible = v;
            n.bound_frame = f;
            n.available = a;
        }
        missing.sort();
        missing.dedup();
        for m in missing {
            let w = format!("Quelle „{m}“{MISSING_SOURCE}");
            if !self.warnings.contains(&w) {
                self.warnings.push(w);
            }
        }
        changed
    }

    /// Verfügbarkeit eines Elements (§7.10): ein Binding auf `Accessibility` mit Wert 0 oder
    /// eine über `Action` gebundene, nicht verfügbare Aktion macht es unverfügbar. Ein Binding
    /// auf `Action`, dessen `SourcePin` nicht `Action` ist, wählt nur die auszulösende Aktion
    /// und lässt das Element verfügbar (`skin-data-providers.md` §10 v0.11) – außer der Pin ist
    /// eine Aktion eines Skin-Objekts (`<TabControl>.ScrollDown`, `skin-layout.md` Testfall 15;
    /// Rückfrage 71): solche Pins fragt weiter `action_available` (Wert-Pins wie `ActivePage`
    /// sind dort immer verfügbar).
    fn node_available(&self, n: &Node, snapshot: &[bool]) -> bool {
        n.bindings.iter().all(|b| {
            if b.target_pin.eq_ignore_ascii_case("Accessibility") {
                self.source_value(&b.source, &b.source_pin, snapshot)
                    .is_none_or(|v| b.apply(v).is_true())
            } else if b.target_pin.eq_ignore_ascii_case("Action")
                && self.is_search_cancel(&b.source, &b.source_pin)
            {
                // Leeren nur, wenn es etwas zu leeren gibt (V4; BUG-119: im eigenen Feld)
                self.search_named_has_text(&b.source)
            } else if b.target_pin.eq_ignore_ascii_case("Action")
                && (b.source_pin.eq_ignore_ascii_case("Action")
                    || self.object_class(&b.source).is_some())
            {
                self.pin_source.action_available(
                    &b.source,
                    &b.source_pin,
                    self.object_class(&b.source),
                )
            } else {
                true
            }
        })
    }

    /// `AutoHide` mit den berechneten Elterngrößen auswerten (§7.5). Bei `laLeft`/`laRight`
    /// zählt die Breite des Elternobjekts, bei `laTop`/`laBottom` die Höhe, bei `laClient` die
    /// Breite [UNBESTÄTIGT, Rückfrage 47]. Liefert, ob sich eine Sichtbarkeit geändert hat.
    fn apply_auto_hide(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.nodes.len() {
            let (Some(bg), Some(p)) = (self.nodes[i].background, self.nodes[i].parent) else {
                continue;
            };
            if !bg.auto_hide {
                continue;
            }
            let pr = self.nodes[p].rect;
            let extent = match bg.alignment {
                Alignment::Top | Alignment::Bottom => pr.h,
                Alignment::Left | Alignment::Right | Alignment::Client => pr.w,
            };
            let hidden = extent < bg.auto_hide_threshold;
            let n = &mut self.nodes[i];
            if n.auto_hidden != hidden {
                n.auto_hidden = hidden;
                changed = true;
            }
            if hidden && n.visible {
                n.visible = false;
                changed = true;
            }
        }
        changed
    }

    /// Aufgelöste Hintergrundfarbe von Objekt `i` (ARGB).
    pub fn color_of(&self, i: usize) -> Option<u32> {
        self.resources.resolve_color(self.nodes[i].color.as_ref()?)
    }

    /// Aufgelöste Bildeigenschaft von Objekt `i`.
    pub fn texture_of(&self, i: usize) -> Option<ResolvedTexture> {
        self.resources
            .resolve_texture(self.nodes[i].texture.as_ref()?)
    }

    /// Aufgelöste Schrift `property` (z. B. `Font`) von Objekt `i` (`skin-resources.md` §5).
    pub fn font_of(&self, i: usize, property: &str) -> Option<FontSpec> {
        let p = props::find(&self.nodes[i].properties, property)?;
        Some(self.resources.resolve_font(p))
    }

    /// Lädt alle Bilder, die Objekte oder Texturen-Einträge nennen.
    fn preload_images(&mut self, skin: &Skin, index: &ResourceIndex, shared: &mut ImageCache) {
        let mut names: Vec<String> = Vec::new();
        for i in 0..self.nodes.len() {
            if let Some(t) = self.texture_of(i) {
                names.push(t.image);
            }
            // Pfeilknöpfe der `ScrollBar` (§7.13)
            for p in [
                "SkinButtonUp",
                "SkinButtonDown",
                "TextureSplitter",
                "SkinThumb",
                // `SpectrumDisplay` (`skin-visual.md` §1)
                "PeakColumns",
                "PeakLimits",
            ] {
                if let Some(t) = self.texture_prop(i, p) {
                    names.push(t.image);
                }
            }
            // Registertextur `TabsOptions.Skin` (`skin-list-controls.md` §1.3)
            if let Some(t) = self.tab_texture(i) {
                names.push(t.image);
            }
            // Texturen der verknüpften Listen (`skin-list-controls.md` §3)
            names.extend(self.list_textures(i).into_iter().map(|t| t.image));
        }
        // Gruppe `menu` (U3)
        names.extend(self.menu_textures());
        let ids: Vec<String> = self.resources.ids().map(str::to_owned).collect();
        for id in ids {
            let t = TextureRef {
                link: Some(id),
                ..TextureRef::default()
            };
            if let Some(r) = self.resources.resolve_texture(&t) {
                names.push(r.image);
            }
        }
        for n in names {
            self.load_image(skin, index, &n, shared);
        }
    }

    /// Eigenschaft des Formulars im Schema (`skin/forms/form/properties`, z. B.
    /// `InitialVisible`, `DisplayName`; Antwort 532).
    pub fn form_property(&self, name: &str) -> Option<&str> {
        props::value(&self.form_props, name)
    }

    /// Attribut `attr` der Fenster-Eigenschaft `name` (BUG-143: `Placement` mit `margins`).
    pub fn form_property_attr(&self, name: &str, attr: &str) -> Option<&str> {
        self.form_props
            .iter()
            .find(|p| {
                p.get_attr("name")
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .and_then(|p| p.get_attr(attr))
    }

    /// Text mit `@Lng:N;` in der Sprache des Skins (BUG-115: `DisplayName`).
    pub fn localize(&self, text: &str) -> String {
        self.localization.localize(text)
    }

    /// Anfangsgröße (`skin-layout.md` §7.3): `InitialSize` aus dem Schema, begrenzt auf
    /// Mindest- und Höchstgröße; ohne `InitialSize` die Mindestgröße.
    pub fn initial_size(&self) -> (u32, u32) {
        let min = self.min_size();
        let Some([w, h]) =
            props::value(&self.form_props, "InitialSize").and_then(props::parse_list::<2>)
        else {
            return min;
        };
        let max = self.max_size();
        let fit = |v: i32, lo: u32, hi: Option<u32>| {
            let mut v = v.max(0) as u32;
            if let Some(hi) = hi {
                v = v.min(hi);
            }
            v.max(lo).min(MAX_FORM_SIZE)
        };
        (fit(w, min.0, max.0), fit(h, min.1, max.1))
    }

    /// Höchstgröße des Formulars je Richtung (`None` = unbegrenzt): Höchstgröße des
    /// Wurzel-Containers `layout` nach §7.11 (v0.9), nie kleiner als die Mindestgröße.
    pub fn max_size(&self) -> (Option<u32>, Option<u32>) {
        let min = self.min_size();
        let (mw, mh) = self.node_max_size(0);
        let fit = |m: Option<i32>, lo: u32| m.map(|v| (v.max(0) as u32).clamp(lo, MAX_FORM_SIZE));
        (fit(mw, min.0), fit(mh, min.1))
    }

    /// Höchstgröße eines Hintergrundobjekts je Richtung (§7.11): eigene (`SizeMaximal`;
    /// Wunschgröße bei `AllowResizeBy… = False`), begrenzt durch die sichtbaren Kinder quer zu
    /// ihrer Seite; nie kleiner als die Wunschgröße. Gilt rekursiv für den ganzen Baum
    /// [UNBESTÄTIGT].
    pub fn node_max_size(&self, i: usize) -> (Option<i32>, Option<i32>) {
        let bg = self.nodes[i].background.unwrap_or_default();
        let pref = self.preferred_size(i);
        let own = |allow: bool, m: Option<i32>, p: i32| {
            if !allow {
                Some(p)
            } else {
                m.filter(|&v| v > 0)
            }
        };
        let mut w = own(bg.grows_width(), bg.size_max.map(|s| s.0), pref.0);
        let mut h = own(bg.grows_height(), bg.size_max.map(|s| s.1), pref.1);
        let lim = |cur: &mut Option<i32>, v: Option<i32>| {
            if let Some(v) = v {
                *cur = Some(cur.map_or(v, |c| c.min(v)));
            }
        };
        let items: Vec<usize> = self
            .visible_items(i)
            .into_iter()
            .filter(|&c| !self.nodes[c].background.unwrap_or_default().auto_hide)
            .collect();
        if self.is_tabbed_group(i) {
            // die aktive Seite bekommt das ganze Rechteck (§7.6), sie begrenzt beide Richtungen
            if let Some(&c) = items.first() {
                let (cw, ch) = self.node_max_size(c);
                lim(&mut w, cw);
                lim(&mut h, ch);
            }
        } else {
            // Platz der Rand-Kinder je Richtung (wie §2.3)
            let (mut edge_w, mut edge_h) = (0, 0);
            let mut clients = Vec::new();
            for &c in &items {
                let cbg = self.nodes[c].background.unwrap_or_default();
                let [ml, mt, mr, mb] = cbg.margins;
                let (cw, ch) = self.node_max_size(c);
                let (pw, ph) = self.outer_size(c);
                match cbg.alignment {
                    Alignment::Top | Alignment::Bottom => {
                        edge_h += ph;
                        lim(&mut w, cw.map(|v| v + ml + mr));
                    }
                    Alignment::Left | Alignment::Right => {
                        edge_w += pw;
                        lim(&mut h, ch.map(|v| v + mt + mb));
                    }
                    Alignment::Client => clients.push((c, cbg.margins, cw, ch)),
                }
            }
            // Client-Kinder: quer zur LayoutDirection begrenzt jedes, in LayoutDirection die
            // Summe, sofern alle begrenzt sind [UNBESTÄTIGT, Rückfrage 56]
            let horizontal = self.client_direction(i) == LayoutDirection::Horizontal;
            let mut along: Option<i32> = Some(0);
            for &(_, [ml, mt, mr, mb], cw, ch) in &clients {
                let ow = cw.map(|v| v + ml + mr);
                let oh = ch.map(|v| v + mt + mb);
                let (a, across) = if horizontal { (ow, oh) } else { (oh, ow) };
                along = along.zip(a).map(|(s, v)| s + v);
                if horizontal {
                    lim(&mut h, across.map(|v| v + edge_h));
                } else {
                    lim(&mut w, across.map(|v| v + edge_w));
                }
            }
            if !clients.is_empty() {
                if horizontal {
                    lim(&mut w, along.map(|v| v + edge_w));
                } else {
                    lim(&mut h, along.map(|v| v + edge_h));
                }
            }
        }
        (w.map(|v| v.max(pref.0)), h.map(|v| v.max(pref.1)))
    }

    /// Name des Formulars (Ressourcenname).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Alle Objekte, Wurzel zuerst, in Baumreihenfolge (Vorordnung).
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// BUG-129: Namen aller benannten Elemente dieses und der eingebetteten Formulare.
    pub fn element_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.nodes.iter().filter_map(|n| n.name.clone()).collect();
        for d in self.docked.iter().chain(self.undocked.iter()) {
            v.extend(d.form.element_names());
        }
        v
    }

    /// BUG-129 (`skin-kompatibilitaet.md` K7): Elementnamen aller Formulare des Skins für
    /// `FindObject` (dieses und eingebettete Formulare); Elemente anderer Fenster werden über
    /// die geteilten Änderungen geschrieben.
    pub fn set_foreign_elements(&mut self, names: Arc<std::collections::HashSet<String>>) {
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.set_foreign_elements(names.clone());
        }
        self.foreign_elements = names;
    }

    /// Erstes Objekt mit diesem Namen.
    pub fn find(&self, name: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.name.as_deref() == Some(name))
    }

    /// Stelle des letzten Maus-Drucks im Fenster (H5c), falls es einen gab.
    pub fn last_press(&self) -> Option<(i32, i32)> {
        self.last_press
    }

    /// Objekt nach Name ohne Beachtung der Groß-/Kleinschreibung (wie Bindings, H5c).
    fn find_ci(&self, name: &str) -> Option<&Node> {
        self.name_index
            .get(&name.to_ascii_lowercase())
            .map(|&k| &self.nodes[k])
    }

    /// Quelle `from` in allen Bindungen des Formulars (auch eingebetteter und abgelöster
    /// Formulare) durch `to` ersetzen (R2c, BUG-055: in der Schnellinfo zeigt
    /// `prvPlayingFileInfo` den überfahrenen Eintrag, Rückfrage 498). Liefert die Anzahl.
    pub fn rebind_source(&mut self, from: &str, to: &str) -> usize {
        let mut n = 0;
        for node in &mut self.nodes {
            for b in &mut node.bindings {
                if b.source.eq_ignore_ascii_case(from) {
                    b.source = to.to_owned();
                    n += 1;
                }
            }
        }
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            n += d.form.rebind_source(from, to);
        }
        n
    }

    /// Ist das Formular `name` in einen Dock-Bereich eingebettet (auch verschachtelt)?
    pub fn embeds_form(&self, name: &str) -> bool {
        self.docked
            .iter()
            .any(|d| d.form.name.eq_ignore_ascii_case(name) || d.form.embeds_form(name))
    }

    /// Hinweise beim Laden (z. B. nicht gefundene Bilder) und beim ersten Zeichnen
    /// (beschädigte Bilder, Antwort 444).
    pub fn warnings(&self) -> Vec<String> {
        let mut out = self.warnings.clone();
        let late = self.late_warnings.lock().unwrap_or_else(|p| p.into_inner());
        out.extend(late.iter().filter(|w| !self.warnings.contains(w)).cloned());
        out
    }

    fn build(&mut self, el: &Element, parent: Option<usize>, depth: usize) -> usize {
        let kind = if el.name == "item" {
            NodeKind::Background
        } else {
            NodeKind::Control
        };
        let props = props::properties(el);
        let mut class = el.get_attr("class").unwrap_or_default().to_owned();
        // Klassennamen der Stufe 1 (`skin-legacy-aimp2.md` §2) als Hintergrundklassen
        // (Übergangslösung, Rückfrage 127)
        if kind == NodeKind::Background {
            for (old, new) in [
                ("Item", "LayoutItem"),
                ("Container", "LayoutContainer"),
                ("Texture", "LayoutTexture"),
                ("DockSite", "LayoutDockSite"),
            ] {
                if class.eq_ignore_ascii_case(old) {
                    class = new.to_owned();
                }
            }
        }
        let link = el
            .get_attr("link")
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned);
        let name = el.get_attr("name").map(str::to_owned);
        let label = name.clone().unwrap_or_else(|| class.clone());
        let bool_prop = |n: &str| props::value(&props, n).and_then(props::parse_bool);
        // J1 (`jamps-format.md` §3): Elemente unbekannter Erweiterungen (`jam.*`) werden
        // übergangen – unsichtbar, ohne Bindungen; der Platz bleibt leer
        let unknown_ext = jam_skin_format::jamps::is_extension_name(&class)
            && !jam_skin_format::jamps::is_known_extension(&class);
        let visible = !unknown_ext
            && bool_prop("Visible").unwrap_or(true)
            && bool_prop("InitialVisible").unwrap_or(true);
        let image_prop = match kind {
            NodeKind::Background => "Texture",
            NodeKind::Control => "Skin",
        };
        let mut warnings = Vec::new();
        let texture = props::find(&props, image_prop)
            .map(TextureRef::parse)
            .filter(TextureRef::is_set);
        let color = props::find(&props, "Color").and_then(|p| {
            let mut w = Vec::new();
            let c = ColorRef::parse_property(p, &mut w);
            warnings.extend(w.into_iter().map(|w| format!("„{label}“: {w}")));
            c
        });
        let mut bindings = Binding::parse_all(&props, &label, &mut warnings);
        if unknown_ext {
            bindings.clear();
        }
        let background = (kind == NodeKind::Background).then(|| {
            let alignment = match props::value(&props, "Alignment") {
                None => Alignment::Top,
                Some(v) => Alignment::parse(v).unwrap_or_else(|| {
                    warnings.push(format!("„{label}“: unbekanntes Alignment „{v}“, laTop"));
                    Alignment::Top
                }),
            };
            let (auto_width, auto_height) = match props::value(&props, "AutoSize") {
                None => (false, false),
                Some(v) => match props::parse_bool(v) {
                    Some(b) => (b, b),
                    None => {
                        let has = |t: &str| v.split(',').any(|x| x.trim().eq_ignore_ascii_case(t));
                        (has("csWidth"), has("csHeight"))
                    }
                },
            };
            let pair = |n: &str| {
                props::value(&props, n)
                    .and_then(props::parse_list::<2>)
                    .map(|[a, b]| (a.max(0), b.max(0)))
            };
            let direction = match props::value(&props, "LayoutDirection").map(str::trim) {
                Some(v) if v.eq_ignore_ascii_case("ldHorizontal") => LayoutDirection::Horizontal,
                Some(v) if v.eq_ignore_ascii_case("ldVertical") => LayoutDirection::Vertical,
                _ => LayoutDirection::Default,
            };
            BackgroundProps {
                alignment,
                level: props::value(&props, "AlignmentLevel")
                    .and_then(props::parse_int)
                    .unwrap_or(0),
                margins: props::value(&props, "AlignmentMargins")
                    .and_then(props::parse_list::<4>)
                    .unwrap_or([0; 4]),
                allow_width: bool_prop("AllowResizeByWidth").unwrap_or(true),
                allow_height: bool_prop("AllowResizeByHeight").unwrap_or(true),
                auto_width,
                auto_height,
                size_min: pair("SizeMinimal"),
                size_max: pair("SizeMaximal"),
                direction,
                auto_hide: bool_prop("AutoHide").unwrap_or(false),
                auto_hide_threshold: props::value(&props, "AutoHideParentSizeThreshold")
                    .and_then(props::parse_int)
                    .unwrap_or(0),
            }
        });
        let place = (kind == NodeKind::Control).then(|| {
            let p = props::find(&props, "PlaceInfo");
            if p.is_none() {
                warnings.push(format!("„{label}“: ohne PlaceInfo"));
            }
            let get = |a: &str| p.and_then(|p| p.get_attr(a));
            PlaceInfo {
                anchors: get("anchors")
                    .and_then(props::parse_list::<4>)
                    .map(|a| a.map(|v| v != 0))
                    .unwrap_or([true, true, false, false]),
                margins: get("margins")
                    .and_then(props::parse_list::<4>)
                    .unwrap_or([0; 4]),
                size: get("Size")
                    .and_then(props::parse_list::<2>)
                    .map(|[w, h]| (w, h))
                    .unwrap_or((0, 0)),
            }
        });
        let frame = if kind == NodeKind::Background {
            props::value(&props, "State")
                .and_then(props::parse_int)
                .map_or(0, |v| v.max(0) as u32)
        } else {
            0
        };
        let node = Node {
            kind,
            class,
            link,
            name,
            depth,
            parent,
            items: Vec::new(),
            controls: Vec::new(),
            zorder: props::value(&props, "ZOrder").and_then(props::parse_int),
            visible,
            static_visible: visible,
            auto_hidden: false,
            bindings,
            clip_children: bool_prop("ClipChildren").unwrap_or(false),
            color,
            texture,
            frame,
            bound_frame: None,
            available: true,
            mouse: MouseLook::Normal,
            drag_value: None,
            rating_hover: None,
            background,
            place,
            properties: props,
            rect: Rect::default(),
            splitter: None,
        };
        self.warnings.extend(warnings);
        let idx = self.nodes.len();
        self.nodes.push(node);
        if kind == NodeKind::Background {
            for c in el
                .children_named("items")
                .flat_map(|i| i.children_named("item"))
            {
                let ci = self.build(c, Some(idx), depth + 1);
                self.nodes[idx].items.push(ci);
            }
        }
        for c in el
            .children_named("controls")
            .flat_map(|i| i.children_named("control"))
        {
            let ci = self.build(c, Some(idx), depth + 1);
            self.nodes[idx].controls.push(ci);
        }
        idx
    }

    /// Löst einen Bildverweis auf (`skin-layout.md` §5): Bildsatz gleichen Namens → Variante für
    /// 96 dpi, sonst das Bild selbst; Suche wie `Skin::resolve` (über `index`).
    fn load_image(
        &mut self,
        skin: &Skin,
        index: &ResourceIndex,
        reference: &str,
        shared: &mut ImageCache,
    ) {
        let key = reference.to_lowercase();
        if self.images.contains_key(&key) {
            return;
        }
        // H5c: schon von einem anderen Formular dieses Ladevorgangs vorgemerkt
        if let Some((img, warning)) = shared.get(&key) {
            let mut img = img.clone();
            img.late = self.late_warnings.clone();
            self.warnings.extend(warning.iter().cloned());
            self.images.insert(key, img);
            return;
        }
        let before = self.warnings.len();
        let mut target = reference.to_owned();
        // D3: übrige Varianten des Bildsatzes (dpi, Ressourcenname) und dpi des Grundbilds
        let mut others: Vec<(u32, String)> = Vec::new();
        let mut base_dpi = 96;
        if let Some(set) = index.resolve(skin, Some(ResourceKind::ImageSet), reference) {
            let parsed = read_any(&set.data)
                .ok()
                .and_then(|(_, d)| d.into_single_root().ok())
                .and_then(|e| ImageSet::from_element(&e).ok());
            match parsed.as_ref().and_then(|s| s.select(96)) {
                Some(v) => {
                    target = v.image.clone();
                    base_dpi = v.dpi.max(1);
                    others = parsed
                        .iter()
                        .flat_map(|s| s.variants.iter())
                        .filter(|o| o.dpi != v.dpi && o.dpi > 0)
                        .map(|o| (o.dpi, o.image.clone()))
                        .collect();
                }
                None => self
                    .warnings
                    .push(format!("Bildsatz „{reference}“ nicht lesbar")),
            }
        }
        let lazy = |name: &str, late: &LateWarnings| {
            let r = index.resolve(skin, Some(ResourceKind::Image), name)?;
            [&b"ACLIMG32"[..], b"ASEIMG32", b"MySknImg"]
                .iter()
                .any(|m| r.data.starts_with(m))
                .then(|| LazyImage {
                    reference: name.to_owned(),
                    data: Some(Arc::from(r.data.as_slice())),
                    cell: Arc::default(),
                    late: late.clone(),
                    alts: Arc::new([]),
                    dpi: 96,
                })
        };
        let alts: Arc<[(u32, LazyImage)]> = others
            .iter()
            .filter_map(|(d, n)| Some((*d, lazy(n, &self.late_warnings)?)))
            .collect();
        let img = match index.resolve(skin, Some(ResourceKind::Image), &target) {
            None => {
                self.warnings
                    .push(format!("Bild „{reference}“ nicht gefunden"));
                LazyImage::missing(reference)
            }
            // H3: nur die Signatur jetzt prüfen, entpackt wird beim ersten Zugriff
            Some(r)
                if ![&b"ACLIMG32"[..], b"ASEIMG32", b"MySknImg"]
                    .iter()
                    .any(|m| r.data.starts_with(m)) =>
            {
                self.warnings.push(format!(
                    "Bild „{reference}“ nicht lesbar: unbekanntes Bildformat"
                ));
                LazyImage::missing(reference)
            }
            Some(r) => LazyImage {
                reference: reference.to_owned(),
                data: Some(Arc::from(r.data.as_slice())),
                cell: Arc::default(),
                late: self.late_warnings.clone(),
                alts,
                dpi: base_dpi,
            },
        };
        shared.insert(key.clone(), (img.clone(), self.warnings[before..].to_vec()));
        self.images.insert(key, img);
    }

    /// Bild nach Name (entpackt es beim ersten Zugriff).
    fn image_arc(&self, name: &str) -> Option<Arc<SkinImage>> {
        self.images.get(&name.to_lowercase())?.get().cloned()
    }

    fn image_named(&self, name: &str) -> Option<&SkinImage> {
        self.images.get(&name.to_lowercase())?.get().map(|a| &**a)
    }

    /// Ist das Bild `name` vorgemerkt (gefunden, ob entpackt oder nicht; Diagnose und Tests)?
    pub fn image_known(&self, name: &str) -> bool {
        self.images
            .get(&name.to_lowercase())
            .is_some_and(|i| i.data.is_some())
    }

    /// Ist das Bild `name` schon entpackt (H3: erst bei Bedarf; Diagnose und Tests)?
    pub fn image_decoded(&self, name: &str) -> bool {
        self.images
            .get(&name.to_lowercase())
            .is_some_and(LazyImage::decoded)
    }

    fn image_of(&self, i: usize) -> Option<&SkinImage> {
        self.image_named(&self.texture_of(i)?.image)
    }

    /// Größe eines Einzelbilds des Bildes von Objekt `i`.
    fn image_size(&self, i: usize) -> (i32, i32) {
        self.image_of(i)
            .and_then(|img| img.frame_rect(0))
            .map_or((0, 0), |r| (r.width as i32, r.height as i32))
    }

    fn visible_items(&self, i: usize) -> Vec<usize> {
        self.nodes[i]
            .items
            .iter()
            .copied()
            .filter(|&c| self.nodes[c].visible)
            .collect()
    }

    /// BUG-095 (`skin-layout.md` §7.14 v0.6, Antwort 539): Kinder von `i`, die angeordnet werden
    /// und Platz brauchen. Bei einem `LayoutSplitView` mit zwei sichtbaren Kindern zählt ein
    /// leerer `LayoutDockSite` (kein Formular angedockt, z. B. nach dem Abdocken in M5) nicht:
    /// das andere Kind bekommt den ganzen Inhalt, keine Teilerspur, sein `SizeMinimal` zählt
    /// nicht zur Mindestgröße.
    fn layout_items(&self, i: usize) -> Vec<usize> {
        let mut items = self.visible_items(i);
        if self.nodes[i].class.eq_ignore_ascii_case("LayoutSplitView") && items.len() == 2 {
            let empty: Vec<usize> = items
                .iter()
                .copied()
                .filter(|&c| self.is_empty_dock_site(c))
                .collect();
            if empty.len() == 1 {
                items.retain(|c| !empty.contains(c));
            }
        }
        items
    }

    /// Dock-Bereich ohne angedocktes Formular?
    fn is_empty_dock_site(&self, c: usize) -> bool {
        let n = &self.nodes[c];
        n.kind == NodeKind::Background
            && n.class.eq_ignore_ascii_case("LayoutDockSite")
            && !self.docked.iter().any(|d| d.node == c)
    }

    /// Richtung, in der die Client-Kinder von `i` liegen (§2.1 v0.11): `ldDefault` bei
    /// oben/unten nebeneinander, bei links/rechts untereinander, sonst die berechnete Richtung
    /// des Elternobjekts; an der Wurzel `layout` waagerecht.
    fn client_direction(&self, i: usize) -> LayoutDirection {
        let n = &self.nodes[i];
        let bg = n.background.unwrap_or_default();
        match bg.direction {
            LayoutDirection::Default => match (bg.alignment, n.parent) {
                (_, None) => LayoutDirection::Horizontal,
                (Alignment::Top | Alignment::Bottom, _) => LayoutDirection::Horizontal,
                (Alignment::Left | Alignment::Right, _) => LayoutDirection::Vertical,
                (Alignment::Client, Some(p)) => self.client_direction(p),
            },
            d => d,
        }
    }

    /// Ist Objekt `i` eine `LayoutTabbedGroup` (§7.6)?
    fn is_tabbed_group(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.kind == NodeKind::Background && n.class.eq_ignore_ascii_case("LayoutTabbedGroup")
    }

    /// Wunschgröße eines Hintergrundobjekts (§2.3 v0.4): je Richtung das Maximum aus der
    /// eigenen Vorgabe (`SizeMinimal`, mindestens die Größe eines Einzelbilds der `Texture`)
    /// und dem Platzbedarf der sichtbaren Kinder. `SizeMaximal` verkleinert die Wunschgröße
    /// nicht [UNBESTÄTIGT, Rückfrage 46]; `AutoSize` wird nicht ausgewertet.
    pub fn preferred_size(&self, i: usize) -> (i32, i32) {
        let n = &self.nodes[i];
        let bg = n.background.unwrap_or_default();
        let tex = self.image_size(i);
        let min = bg.size_min.unwrap_or((0, 0));
        // Dock-Bereich mit eingebettetem Formular (§7.12 v0.12/v0.13): dessen Mindestgröße im
        // angedockten Zustand minus ContentExtends; SizeMinimal und Textur zählen dann nicht.
        // BUG-145: die Regel aus BUG-125 (SizeMinimal zählt zusätzlich, Antwort 559) ist
        // zurückgenommen – Antwort 559 berichtigt (ACS3 `NewSkin`: Dock 353,333, Formular
        // 353×307, Referenz 168 + 307 = 475)
        if let Some(d) = self.docked.iter().find(|d| d.node == i) {
            let [l, t, r, b] = self.content_extends(i);
            return (
                (d.docked_min.0 - l - r).max(0),
                (d.docked_min.1 - t - b).max(0),
            );
        }
        let (cw, ch) = self.children_size(i);
        (
            min.0.max(tex.0).max(cw).max(0),
            min.1.max(tex.1).max(ch).max(0),
        )
    }

    /// Platzbedarf der sichtbaren Hintergrund-Kinder (§2.3 v0.4): von innen nach außen, also in
    /// umgekehrter Reihenfolge von §2.2 Schritt 2. Objekte mit `AutoHide` zählen nicht (§7.5).
    /// BUG-116 (`skin-data-providers.md` v0.8): Ein `LayoutScrollView` trägt seinen Inhalt
    /// nicht bei (er wird gerollt).
    fn children_size(&self, i: usize) -> (i32, i32) {
        if self.scroll_content_free && self.is_scroll_view(i) {
            return (0, 0);
        }
        self.content_size(i)
    }

    /// BUG-116/124 (`skin-data-providers.md` v0.8): Für eigene Fenster des Skins zählt der
    /// Inhalt eines `LayoutScrollView` nicht zur Mindest- bzw. Anfangsgröße und wird in eigener
    /// Höhe angeordnet (gerollt). Hauptfenster und übrige Formulare bleiben wie vor BUG-116
    /// (BUG-124: dort verschob die Regel die Anordnung). Gilt auch für eingebettete Formulare.
    pub fn set_scroll_content_free(&mut self, on: bool) {
        self.scroll_content_free = on;
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.set_scroll_content_free(on);
        }
    }

    /// Platzbedarf der Kinder wie [`Form::children_size`], auch in einem `LayoutScrollView`
    /// (dort die Höhe seines Inhalts).
    fn content_size(&self, i: usize) -> (i32, i32) {
        if self.is_tabbed_group(i) {
            // Platzbedarf der aktiven Seite (§7.6 [UNBESTÄTIGT]); ohne Ränder, wie im Layout
            return self
                .visible_items(i)
                .first()
                .map_or((0, 0), |&c| self.preferred_size(c));
        }
        let mut items: Vec<usize> = self
            .layout_items(i)
            .into_iter()
            .filter(|&c| !self.nodes[c].background.unwrap_or_default().auto_hide)
            .collect();
        sort_for_layout(&self.nodes, &mut items);
        let horizontal = self.client_direction(i) == LayoutDirection::Horizontal;
        let (mut w, mut h) = (0, 0);
        // 1. Client-Kinder: Summe in LayoutDirection, quer dazu Maximum
        for &c in items.iter().filter(|&&c| {
            self.nodes[c].background.unwrap_or_default().alignment == Alignment::Client
        }) {
            let (cw, ch) = self.outer_size(c);
            if horizontal {
                w += cw;
                h = h.max(ch);
            } else {
                w = w.max(cw);
                h += ch;
            }
        }
        // 2./3. übrige Kinder von innen nach außen
        for &c in items.iter().rev() {
            let (cw, ch) = self.outer_size(c);
            match self.nodes[c].background.unwrap_or_default().alignment {
                Alignment::Top | Alignment::Bottom => {
                    h += ch;
                    w = w.max(cw);
                }
                Alignment::Left | Alignment::Right => {
                    w += cw;
                    h = h.max(ch);
                }
                Alignment::Client => {}
            }
        }
        (w, h)
    }

    /// Wunschgröße plus `AlignmentMargins`.
    fn outer_size(&self, c: usize) -> (i32, i32) {
        let [ml, mt, mr, mb] = self.nodes[c].background.unwrap_or_default().margins;
        let (w, h) = self.preferred_size(c);
        (w + ml + mr, h + mt + mb)
    }

    /// Mindestgröße des Formulars = Wunschgröße der Wurzel (§2.3 v0.4).
    pub fn min_size(&self) -> (u32, u32) {
        let (w, h) = self.preferred_size(0);
        (
            (w.max(1) as u32).min(MAX_FORM_SIZE),
            (h.max(1) as u32).min(MAX_FORM_SIZE),
        )
    }

    /// Berechnet alle Rechtecke für die Formulargröße `size` (Wurzel = (0, 0, B, H)) im
    /// iterativen Ablauf von §7.5: Layout, `AutoHide` auswerten, Bindings mit Objekten als
    /// Quelle neu auswerten, bei geänderter Sichtbarkeit erneut; höchstens
    /// [`MAX_LAYOUT_PASSES`] Layout-Durchläufe, dann Abbruch mit Warnung.
    pub fn layout(&mut self, size: (u32, u32)) {
        let (w, h) = (
            size.0.min(MAX_FORM_SIZE) as i32,
            size.1.min(MAX_FORM_SIZE) as i32,
        );
        self.layout_in(Rect::new(0, 0, w, h));
    }

    /// Layout mit dem Wurzel-Rechteck `root` (eingebettete Formulare: Rechteck des
    /// Dock-Bereichs, §7.12), danach die eingebetteten Formulare.
    fn layout_in(&mut self, root: Rect) {
        let (w, h) = (root.w, root.h);
        self.last_root = Some(root);
        self.refresh_bindings();
        let mut stable = false;
        for _ in 0..MAX_LAYOUT_PASSES {
            self.layout_node(0, root);
            let mut changed = self.apply_auto_hide();
            changed |= self.update_visibility();
            if !changed {
                stable = true;
                break;
            }
        }
        if !stable {
            // das gezeichnete Layout passt zu den letzten Sichtbarkeiten (§7.5 v0.11)
            self.layout_node(0, root);
        }
        // Skripte des Ruhezustands (`skin-script-runtime.md` §2.1); haben sie etwas geändert,
        // wird das Layout mit den neuen Werten wiederholt
        if self.run_scripts() {
            for _ in 0..MAX_LAYOUT_PASSES {
                self.layout_node(0, root);
                let mut changed = self.apply_auto_hide();
                changed |= self.update_visibility();
                if !changed {
                    break;
                }
            }
            self.layout_node(0, root);
        }
        // `OnResize` nach Größenänderungen (T6); ändert ein Skript etwas, erneut anordnen
        if self.fire_resize_events() {
            self.refresh_bindings();
            for _ in 0..MAX_LAYOUT_PASSES {
                self.layout_node(0, root);
                let mut changed = self.apply_auto_hide();
                changed |= self.update_visibility();
                if !changed {
                    break;
                }
            }
            self.layout_node(0, root);
            self.fire_resize_events();
        }
        for k in 0..self.docked.len() {
            let n = &self.nodes[self.docked[k].node];
            if n.visible {
                // ContentExtends (§7.12 v0.11): L, T, R, B über das Dock-Rechteck hinaus
                let [l, t, r, b] = self.content_extends(self.docked[k].node);
                let d = self.nodes[self.docked[k].node].rect;
                let rect = Rect::new(d.x - l, d.y - t, d.w + l + r, d.h + t + b);
                // BUG-137 Teil 2: zuletzt fertig angeordnet (Größe beim Abdocken per Skript)
                if !d.is_empty() {
                    self.docked[k].undock_rect = Some(rect);
                }
                self.docked[k].form.layout_in(rect);
            }
        }
        if stable {
            return;
        }
        let msg = format!(
            "Layout {w}×{h}: Sichtbarkeit nach {MAX_LAYOUT_PASSES} Durchläufen nicht stabil"
        );
        if !self.warnings.contains(&msg) {
            self.warnings.push(msg);
        }
    }

    fn layout_node(&mut self, i: usize, rect: Rect) {
        self.nodes[i].rect = rect;
        self.nodes[i].splitter = None;
        if self.is_tabbed_group(i) {
            // aktive Seite bekommt das ganze Innenrechteck, unabhängig von Alignment (§7.6);
            // Ränder und Min/Max der Seite wirken nicht [UNBESTÄTIGT, Rückfrage 49]
            if let Some(&c) = self.visible_items(i).first() {
                self.layout_node(c, rect);
            }
            self.layout_controls(i);
            return;
        }
        let mut items = self.layout_items(i);
        // BUG-095: ausgelassene Kinder (leerer Dock-Bereich im SplitView) ohne Fläche
        for c in self.visible_items(i) {
            if !items.contains(&c) {
                self.layout_node(c, Rect::new(rect.x, rect.y, 0, 0));
            }
        }
        sort_for_layout(&self.nodes, &mut items);
        let mut r = rect;
        // BUG-116: Inhalt eines `LayoutScrollView` in seiner eigenen Höhe (wird gerollt)
        if self.scroll_content_free && self.is_scroll_view(i) {
            r.h = r.h.max(self.content_size(i).1);
        }
        let mut clients = Vec::new();
        let mut placed = Vec::new();
        for &c in &items {
            let bg = self.layout_background(c);
            let [ml, mt, mr, mb] = bg.margins;
            let avail = shrink(r, bg.margins);
            let (mut pw, mut ph) = self.preferred_size(c);
            // verschobener Teiler (W2): Größe des Nicht-Client-Kinds eines SplitView
            if let Some(&s) = self.split_sizes.get(&i) {
                if items.len() == 2 && bg.alignment != Alignment::Client {
                    let (tw, th) = self.splitter_size(i);
                    match bg.alignment {
                        Alignment::Left | Alignment::Right => {
                            pw = s.clamp(0, (r.w - tw - ml - mr).max(0));
                        }
                        Alignment::Top | Alignment::Bottom => {
                            ph = s.clamp(0, (r.h - th - mt - mb).max(0));
                        }
                        _ => {}
                    }
                }
            }
            // Quer zur Ausrichtung die volle Ausdehnung, ohne SizeMinimal/SizeMaximal (§2.2
            // Schritt 4 v0.14); `AllowResizeBy…` = False hält weiter die Wunschgröße
            // [UNBESTÄTIGT, Rückfrage 94]
            let width = |full: i32| if bg.grows_width() { full } else { pw };
            let height = |full: i32| if bg.grows_height() { full } else { ph };
            let cr = match bg.alignment {
                Alignment::Top => {
                    let rc = Rect::new(avail.x, avail.y, width(avail.w), ph);
                    let used = ph + mt + mb;
                    r.y += used;
                    r.h = (r.h - used).max(0);
                    rc
                }
                Alignment::Bottom => {
                    let rc = Rect::new(avail.x, avail.bottom() - ph, width(avail.w), ph);
                    r.h = (r.h - (ph + mt + mb)).max(0);
                    rc
                }
                Alignment::Left => {
                    let rc = Rect::new(avail.x, avail.y, pw, height(avail.h));
                    let used = pw + ml + mr;
                    r.x += used;
                    r.w = (r.w - used).max(0);
                    rc
                }
                Alignment::Right => {
                    let rc = Rect::new(avail.right() - pw, avail.y, pw, height(avail.h));
                    r.w = (r.w - (pw + ml + mr)).max(0);
                    rc
                }
                Alignment::Client => {
                    clients.push(c);
                    continue;
                }
            };
            placed.push((c, cr));
        }
        // BUG-082 (M5): War das beim Abdocken verborgene Objekt das Client-Kind und bleibt
        // keines übrig, nimmt das innerste Randkind den frei gewordenen Platz ein (wie AIMP:
        // „die Bibliothek nimmt die frei gewordene Breite ein“, Befund Spec-Team). BUG-095:
        // ebenso, wenn es ein Randkind war (z. B. Playlist `laLeft`, Bibliothek `laRight` mit
        // fester Breite) – sonst bliebe der Platz leer.
        if clients.is_empty() && !r.is_empty() {
            let freed = self.nodes[i]
                .items
                .iter()
                .any(|&k| self.hidden_by_undock(k));
            if let Some((c, cr)) = placed.last_mut().filter(|_| freed) {
                match self.layout_background(*c).alignment {
                    Alignment::Left => cr.w += r.w,
                    Alignment::Right => {
                        cr.x -= r.w;
                        cr.w += r.w;
                    }
                    Alignment::Top => cr.h += r.h,
                    Alignment::Bottom => {
                        cr.y -= r.h;
                        cr.h += r.h;
                    }
                    Alignment::Client => {}
                }
                r = Rect::new(r.x, r.y, 0, 0);
            }
        }
        // `LayoutSplitView` mit genau zwei sichtbaren Kindern, eines `laClient` (§7.14 v0.16):
        // Teilerspur direkt nach dem anderen Kind, auf der Seite des Client-Kinds, quer über
        // den ganzen Inhalt; Dicke aus Einzelbild 0 von `TextureSplitter` (ohne Bild 0)
        if self.nodes[i].class.eq_ignore_ascii_case("LayoutSplitView")
            && items.len() == 2
            && clients.len() == 1
        {
            let other = items.iter().copied().find(|c| !clients.contains(c));
            let align = other.map(|c| self.layout_background(c).alignment);
            let (tw, th) = self.splitter_size(i);
            let sp = match align {
                Some(Alignment::Left) => {
                    let sp = Rect::new(r.x, rect.y, tw.min(r.w), rect.h);
                    r.x += sp.w;
                    r.w -= sp.w;
                    Some(sp)
                }
                Some(Alignment::Right) => {
                    let w = tw.min(r.w);
                    r.w -= w;
                    Some(Rect::new(r.right(), rect.y, w, rect.h))
                }
                Some(Alignment::Top) => {
                    let sp = Rect::new(rect.x, r.y, rect.w, th.min(r.h));
                    r.y += sp.h;
                    r.h -= sp.h;
                    Some(sp)
                }
                Some(Alignment::Bottom) => {
                    let h = th.min(r.h);
                    r.h -= h;
                    Some(Rect::new(rect.x, r.bottom(), rect.w, h))
                }
                _ => None,
            };
            self.nodes[i].splitter = sp;
        }
        // Client-Kinder teilen den Rest (§2.2 Schritt 3, v0.12)
        if !clients.is_empty() {
            let horizontal = self.client_direction(i) == LayoutDirection::Horizontal;
            placed.extend(self.place_clients(&clients, r, horizontal));
        }
        for (c, rc) in placed {
            self.layout_node(c, rc);
        }
        self.layout_controls(i);
        // `LayoutScrollView` (W4): Texte auf ihre Zeilen strecken, Inhalt um den Bildlauf
        // nach oben schieben
        if self.is_scroll_view(i) {
            self.apply_scroll_view(i);
        }
    }

    /// Client-Kinder im Restrechteck `r` (§2.2 v0.12): Jedes bekommt in `LayoutDirection`
    /// seine Wunschgröße plus einen Anteil am Rest im Verhältnis der Wunschgrößen (nur Kinder,
    /// die in dieser Richtung wachsen dürfen; Bruchteile abgeschnitten, der Rest an das letzte
    /// Kind mit Gewicht; alle Gewichte 0 → gleich verteilt). Quer dazu die volle Ausdehnung.
    /// Ist `SizeMaximal` kleiner als der zugeteilte Platz, wird das Kind darin mittig gesetzt.
    /// Platzierungswerte von `c` für das Anordnen: Ein Dock-Bereich mit eingebettetem Formular
    /// hat keine Untergrenze `SizeMinimal` (§7.12 v0.13).
    fn layout_background(&self, c: usize) -> BackgroundProps {
        let mut bg = self.nodes[c].background.unwrap_or_default();
        if self.docked.iter().any(|d| d.node == c) {
            bg.size_min = None;
        }
        bg
    }

    fn place_clients(&self, clients: &[usize], r: Rect, horizontal: bool) -> Vec<(usize, Rect)> {
        let infos: Vec<(usize, BackgroundProps, (i32, i32))> = clients
            .iter()
            .map(|&c| (c, self.layout_background(c), self.preferred_size(c)))
            .collect();
        let pick = |p: (i32, i32)| if horizontal { p.0 } else { p.1 };
        let along = |bg: &BackgroundProps, p: (i32, i32)| {
            let [ml, mt, mr, mb] = bg.margins;
            if horizontal {
                p.0 + ml + mr
            } else {
                p.1 + mt + mb
            }
        };
        let grows = |bg: &BackgroundProps| {
            if horizontal {
                bg.grows_width()
            } else {
                bg.grows_height()
            }
        };
        let total = if horizontal { r.w } else { r.h };
        let used: i32 = infos.iter().map(|(_, bg, p)| along(bg, *p)).sum();
        let rest = total - used;
        let growers: Vec<usize> = (0..infos.len()).filter(|&k| grows(&infos[k].1)).collect();
        let mut extra = vec![0i32; infos.len()];
        let weight = |k: usize| i64::from(pick(infos[k].2).max(0));
        let wsum: i64 = growers.iter().map(|&k| weight(k)).sum();
        if wsum > 0 {
            let mut given = 0;
            let last = *growers.iter().rev().find(|&&k| weight(k) > 0).unwrap_or(&0);
            for &k in &growers {
                if k == last {
                    continue;
                }
                let share = (i64::from(rest) * weight(k) / wsum) as i32;
                extra[k] = share;
                given += share;
            }
            extra[last] = rest - given;
        } else if let Some((&last, others)) = growers.split_last() {
            // alle Gewichte 0: gleich verteilt, Rest an das letzte Kind [UNBESTÄTIGT]
            let share = rest / growers.len() as i32;
            for &g in others {
                extra[g] = share;
            }
            extra[last] = rest - share * others.len() as i32;
        }
        // Länge in einer Richtung: fest bei AllowResizeBy… = False, sonst Platz, begrenzt auf
        // SizeMinimal; SizeMaximal (> 0) kleiner als der Platz → mittig
        let fit = |slot: i32, allow: bool, pref: i32, min: Option<i32>, max: Option<i32>| {
            if !allow {
                return (0, pref);
            }
            let mut v = slot.max(0);
            if let Some(mn) = min {
                v = v.max(mn);
            }
            match max.filter(|&m| m > 0) {
                Some(mx) if v > mx => ((slot - mx).max(0).div_euclid(2), mx),
                _ => (0, v),
            }
        };
        let mut out = Vec::with_capacity(infos.len());
        let mut pos = if horizontal { r.x } else { r.y };
        for (k, (c, bg, p)) in infos.iter().enumerate() {
            let [ml, mt, mr, mb] = bg.margins;
            let len = (along(bg, *p) + extra[k]).max(0);
            let min = bg.size_min;
            let max = bg.size_max;
            let rc = if horizontal {
                let (ox, w) = fit(
                    len - ml - mr,
                    bg.grows_width(),
                    p.0,
                    min.map(|s| s.0),
                    max.map(|s| s.0),
                );
                let (oy, h) = fit(
                    r.h - mt - mb,
                    bg.grows_height(),
                    p.1,
                    min.map(|s| s.1),
                    max.map(|s| s.1),
                );
                Rect::new(pos + ml + ox, r.y + mt + oy, w, h)
            } else {
                let (oy, h) = fit(
                    len - mt - mb,
                    bg.grows_height(),
                    p.1,
                    min.map(|s| s.1),
                    max.map(|s| s.1),
                );
                let (ox, w) = fit(
                    r.w - ml - mr,
                    bg.grows_width(),
                    p.0,
                    min.map(|s| s.0),
                    max.map(|s| s.0),
                );
                Rect::new(r.x + ml + ox, pos + mt + oy, w, h)
            };
            pos += len;
            out.push((*c, rc));
        }
        out
    }

    fn layout_controls(&mut self, i: usize) {
        let parent = self.nodes[i].rect;
        let controls = self.nodes[i].controls.clone();
        for c in controls {
            let mut p = self.nodes[c].place.unwrap_or_default();
            // `Rating` (`skin-layout.md` v0.17 §7.15): Breite = 5 Einzelbilder der Textur
            if let Some(fw) = self.rating_frame_width(c) {
                p.size.0 = 5 * fw;
            }
            let rel = p.place((parent.w, parent.h));
            let mut rect = Rect::new(parent.x + rel.x, parent.y + rel.y, rel.w, rel.h);
            // BUG-127: `AutoSize` csHeight mit MultiLine – Höhe nach den Zeilen (oben
            // verankert bleibt die Oberkante, nur unten verankert die Unterkante)
            if let Some(h) = self.rich_height(c, rect.w) {
                if !p.anchors[1] && p.anchors[3] {
                    rect.y = rect.bottom() - h;
                }
                rect.h = h;
            }
            self.nodes[c].rect = rect;
            self.layout_controls(c);
        }
    }

    /// Zeichnet das Formular (Ruhezustand, Einzelbild 0) in den Puffer (§4) in zwei
    /// Durchgängen (`skin-layout.md` v0.15 §4.1): erst alle Hintergründe des Baums, dann alle
    /// Steuerelemente (die eines Elternobjekts vor denen seiner Hintergrund-Kinder).
    pub fn render(&self, surface: &mut Surface) {
        self.prefetch_images();
        let clip = surface.bounds();
        self.render_backgrounds(0, surface, &clip);
        self.render_controls(0, surface, &clip);
    }

    /// H5d: Bilder sichtbarer Objekte (auch eingebetteter Formulare), die noch gepackt sind,
    /// vor dem Zeichnen auf mehreren Kernen entpacken (erstes Bild großer ACS4-Skins: sonst
    /// nacheinander beim Zeichnen). Verborgene Objekte bleiben gepackt (H3).
    fn prefetch_images(&self) {
        let mut todo: Vec<&LazyImage> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        self.pending_images(&mut todo, &mut seen);
        if todo.len() < PREFETCH_MIN {
            return;
        }
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(PREFETCH_THREADS);
        let chunk = todo.len().div_ceil(threads);
        std::thread::scope(|sc| {
            for part in todo.chunks(chunk) {
                sc.spawn(move || {
                    for img in part {
                        img.get();
                    }
                });
            }
        });
    }

    /// Noch gepackte Bilder der sichtbaren Objekte (Haupttextur) dieses und der eingebetteten
    /// Formulare.
    fn pending_images<'a>(
        &'a self,
        out: &mut Vec<&'a LazyImage>,
        seen: &mut std::collections::HashSet<*const std::sync::OnceLock<Option<Arc<SkinImage>>>>,
    ) {
        for (i, n) in self.nodes.iter().enumerate() {
            if !n.visible || n.texture.is_none() {
                continue;
            }
            let Some(t) = self.texture_of(i) else {
                continue;
            };
            if let Some(img) = self.images.get(&t.image.to_lowercase()) {
                if img.data.is_some()
                    && img.cell.get().is_none()
                    && seen.insert(Arc::as_ptr(&img.cell))
                {
                    out.push(img);
                }
            }
        }
        for d in &self.docked {
            if self.nodes[d.node].visible {
                d.form.pending_images(out, seen);
            }
        }
    }

    /// Beschnitt für die Kinder von `i` (`ClipChildren`; ein `LayoutScrollView` beschneidet
    /// seinen Inhalt immer, W4).
    fn child_clip(&self, i: usize, clip: &Rect) -> Rect {
        let n = &self.nodes[i];
        if n.clip_children || self.is_scroll_view(i) {
            clip.intersect(&n.rect)
        } else {
            *clip
        }
    }

    /// Kinder einer Liste nach `ZOrder` (stabil, sonst Dokumentreihenfolge).
    fn by_zorder(&self, list: &[usize]) -> Vec<usize> {
        let mut order = list.to_vec();
        order.sort_by_key(|&c| self.nodes[c].zorder.unwrap_or(0));
        order
    }

    /// Durchgang 1: `Color` und `Texture` der Hintergrundobjekte, Eltern vor Kindern. Ein
    /// eingedocktes Formular gilt als (erstes) Hintergrund-Kind des Dock-Bereichs (§4.1
    /// [UNBESTÄTIGT]) und ist auf dessen Rechteck beschnitten (§7.12).
    fn render_backgrounds(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        if !n.visible || clip.is_empty() || n.kind != NodeKind::Background {
            return;
        }
        self.paint_node(i, s, clip);
        self.render_splitter(i, s, clip);
        if let Some(f) = self.docked_form(i) {
            f.render_backgrounds(0, s, &clip.intersect(&n.rect));
        }
        let cc = self.child_clip(i, clip);
        for c in self.by_zorder(&n.items) {
            self.render_backgrounds(c, s, &cc);
        }
    }

    /// Größe von Einzelbild 0 der Textur `TextureSplitter` (§7.14); ohne Bild (0, 0).
    fn splitter_size(&self, i: usize) -> (i32, i32) {
        self.texture_prop(i, "TextureSplitter")
            .and_then(|t| self.image_named(&t.image))
            .and_then(|img| img.frame_rect(0))
            .map_or((0, 0), |f| (f.width as i32, f.height as i32))
    }

    /// `LayoutSplitView` mit Teilerspur unter (`x`, `y`) (W2: Teiler verschieben). Die Spur
    /// greift 3 Pixel weiter als gezeichnet, damit auch dünne Teiler zu fassen sind.
    pub fn splitter_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.nodes.len()).find(|&k| {
            self.nodes[k].visible
                && self.nodes[k].splitter.is_some_and(|sp| {
                    let g = Rect::new(sp.x - 3, sp.y - 3, sp.w + 6, sp.h + 6);
                    g.contains(x, y)
                })
        })
    }

    /// Erster `LayoutSplitView` mit Teilerspur (Sitzung, W2).
    pub fn first_splitter(&self) -> Option<usize> {
        (0..self.nodes.len()).find(|&k| self.nodes[k].splitter.is_some())
    }

    /// Größe des Nicht-Client-Kinds des SplitView `i` und ob der Teiler senkrecht steht
    /// (Kind links/rechts).
    pub fn split_size(&self, i: usize) -> Option<(i32, bool)> {
        self.nodes.get(i)?.splitter?;
        let items = self.visible_items(i);
        let c = items
            .iter()
            .copied()
            .find(|&c| self.layout_background(c).alignment != Alignment::Client)?;
        let r = self.nodes[c].rect;
        match self.layout_background(c).alignment {
            Alignment::Left | Alignment::Right => Some((r.w, true)),
            _ => Some((r.h, false)),
        }
    }

    /// Teiler des SplitView `i` verschieben: Größe des Nicht-Client-Kinds (begrenzt auf den
    /// Platz); `true` bei Änderung.
    pub fn set_split_size(&mut self, i: usize, size: i32) -> bool {
        if self.nodes.get(i).is_none_or(|n| n.splitter.is_none()) {
            return false;
        }
        let before = self.split_size(i);
        self.split_sizes.insert(i, size.max(0));
        self.relayout();
        self.split_size(i) != before
    }

    /// Zeichnet `TextureSplitter` (Einzelbild 0) in die Teilerspur von `i` (§7.14).
    fn render_splitter(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let Some(sp) = self.nodes[i].splitter.filter(|r| !r.is_empty()) else {
            return;
        };
        let Some(tex) = self.texture_prop(i, "TextureSplitter") else {
            return;
        };
        if let Some(img) = self.image_named(&tex.image) {
            draw_skin_image_tinted(s, img, self.tint_color(&tex), 0, sp, clip);
        }
    }

    /// Durchgang 2: die Steuerelemente jedes Hintergrundobjekts, Eltern vor Kindern.
    fn render_controls(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        if !n.visible || clip.is_empty() || n.kind != NodeKind::Background {
            return;
        }
        let cc = self.child_clip(i, clip);
        for c in self.by_zorder(&n.controls) {
            self.render_control(c, s, &cc);
        }
        if let Some(f) = self.docked_form(i) {
            f.render_controls(0, s, &clip.intersect(&n.rect));
        }
        for c in self.by_zorder(&n.items) {
            self.render_controls(c, s, &cc);
        }
    }

    /// Ein Steuerelement, danach direkt seine eigenen Steuerelemente (§4.1 [UNBESTÄTIGT]).
    fn render_control(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        if !n.visible || clip.is_empty() {
            return;
        }
        self.paint_node(i, s, clip);
        let cc = self.child_clip(i, clip);
        for c in self.by_zorder(&n.controls) {
            self.render_control(c, s, &cc);
        }
        // Hintergrund-Kinder eines Steuerelements (kommt nicht vor): beide Durchgänge hier
        for c in self.by_zorder(&n.items) {
            self.render_backgrounds(c, s, &cc);
            self.render_controls(c, s, &cc);
        }
    }

    /// Einzelbild der Haupttextur von Objekt `i` (Knopfzustand, `Animator`, gebundenes bzw.
    /// festes Einzelbild).
    pub(in crate::form) fn image_frame(&self, i: usize, img: &SkinImage) -> u32 {
        let n = &self.nodes[i];
        let is = |c: &str| n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case(c);
        if n.kind == NodeKind::Control && is_button_class(&n.class) {
            button_frame(n, img.frame_count())
        } else if is("Animator") {
            // Zeittakt (`skin-script-runtime.md` §2.2, T6)
            self.animator_frame(i)
        } else {
            match n.bound_frame {
                Some(v) => {
                    let last = i64::from(img.frame_count().max(1) - 1);
                    v.clamp(0, last) as u32
                }
                None => n.frame,
            }
        }
    }

    /// Zeichnet Objekt `i` selbst (ohne Kinder) mit seiner Deckkraft `BlendingModeOpacity`
    /// (BUG-117, `skin-text.md` v0.25/v0.28: 0–255, Vorgabe 255, gilt immer; `BlendingMode` ≠
    /// `bmNormal` wie `bmNormal` [UNBESTÄTIGT]). Die Berichtigung v0.27 (nur mit Modus,
    /// BUG-123) ist zurückgenommen.
    fn paint_node(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let alpha = props::value(&self.nodes[i].properties, "BlendingModeOpacity")
            .and_then(props::parse_int)
            .map_or(255, |v| v.clamp(0, 255) as u8);
        match alpha {
            255 => self.paint_node_inner(i, s, clip),
            0 => {}
            a => {
                let area = self.nodes[i].rect.intersect(clip);
                s.with_opacity(area, a, |s| self.paint_node_inner(i, s, clip));
            }
        }
    }

    /// Zeichnet Objekt `i` selbst (ohne Kinder): Farbe, Bild, klassenabhängige Inhalte, Text.
    fn paint_node_inner(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        // Steuerelemente zeichnen ihre Farbe ebenfalls als Fläche (belegt für `Panel`,
        // `skin-layout.md` §7.1; übrige Klassen: Übergangslösung zu Rückfrage 35)
        // `Color` (Alpha > 0) zuerst, die Textur darüber (SearchEdit: `skin-list-controls.md`
        // v0.2 §2.1)
        let is = |c: &str| n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case(c);
        // `SpectrumDisplay.Color` ist die Säulenfarbe (`skin-visual.md` §1), keine Fläche
        if let Some(c) = self.color_of(i).filter(|_| !is("SpectrumDisplay")) {
            if c >> 24 != 0 {
                s.fill_rect(n.rect, Pargb::from_argb(c), clip);
            }
        }
        if let Some(fw) = self.rating_frame_width(i) {
            self.render_rating(i, fw, s, clip);
        } else if is("Slider") || is("SliderMasked") || is("SeekBar") || is("CoverArtDisplay") {
            if is("SeekBar") {
                self.render_seek_waveform(i, s, clip);
            }
            self.render_slider_or_cover(i, s, clip);
        } else if self.gauge_channel(i).is_some() {
            // Pegel (V3, Vorschlag, Rückfrage 205)
            self.render_gauge(i, s, clip);
        } else if self.is_meter(i) {
            // J1: Erweiterung `jam.LevelMeter` (`jamps-format.md` §3.1)
            self.render_meter(i, s, clip);
        } else if self.is_digit_display(i) {
            // Zeit- und Ziffernanzeigen (`skin-displays.md` §1–§3)
            self.render_digits(i, s, clip);
        } else if self.is_running_line(i) {
            // Laufschrift (§4) mit eigenem Text
            self.render_running_line(i, s, clip);
            return;
        } else if let Some(tex) = self.texture_of(i) {
            if let Some(img) = self.image_named(&tex.image) {
                let frame = self.image_frame(i, img);
                draw_skin_image_tinted(s, img, self.tint_color(&tex), frame, n.rect, clip);
            }
        }
        if n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case("ScrollBar") {
            self.render_scrollbar(i, s, clip);
        }
        // Visualisierung (`skin-visual.md`, U4); `WaveformDisplay` (§9) und die eingebaute
        // Visualisierung der `VisualDisplay` (V4) über `Skin`
        if is("SpectrumDisplay") {
            self.render_spectrum(i, s, clip);
        } else if is("EqualizerDisplay") {
            self.render_equalizer(i, s, clip);
        } else if is("WaveformDisplay") || is("VisualDisplay") {
            self.render_wave(i, s, clip);
        }
        if n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case("TabControl") {
            self.render_tabs(i, s, clip);
        }
        if n.kind == NodeKind::Control && n.link.is_some() {
            self.render_list(i, s, clip);
            // Einfügelinie und Anzahl beim Ziehen (F6a, BUG-031)
            if self.is_playlist(i) {
                self.render_playlist_drag(i, s, clip);
                // BUG-119: Schnellsuche ohne Treffer
                self.render_playlist_no_results(i, s, clip);
            }
        }
        // BUG-127 (Antwort 558): Flächen von `[backcolor]` unter dem Text
        if self.text_enabled && n.kind == NodeKind::Control {
            for (r, c) in self.rich_backgrounds(i) {
                s.fill_rect(r, Pargb::from_argb(c), &clip.intersect(&n.rect));
            }
        }
        // Text (`skin-text.md` §6): Schatten unter dem Text
        let layouts = if self.text_enabled {
            self.text_layouts(i)
        } else {
            Vec::new()
        };
        // Markierung im Suchfeld (BUG-030): Fläche unter dem Text, Schrift darin in der
        // Markierungsfarbe
        let sel = if self.is_search_edit(i) {
            self.search_selection(i)
        } else {
            None
        };
        if let Some((r, fill, _)) = sel {
            s.fill_rect(r, Pargb::from_argb(fill), &clip.intersect(&n.rect));
        }
        for (_, t) in layouts {
            if let Some((m, c)) = &t.shadow {
                text::draw_mask(s, m, *c, clip);
            }
            match sel {
                Some((r, _, fg)) => {
                    let left = Rect::new(clip.x, clip.y, (r.x - clip.x).max(0), clip.h);
                    let right =
                        Rect::new(r.right(), clip.y, (clip.right() - r.right()).max(0), clip.h);
                    for c in [left, right] {
                        let c = c.intersect(clip);
                        if !c.is_empty() {
                            text::draw_mask(s, &t.mask, t.color, &c);
                        }
                    }
                    let mid = Rect::new(r.x, clip.y, r.w, clip.h).intersect(clip);
                    text::draw_mask(s, &t.mask, fg | 0xFF00_0000, &mid);
                }
                None => text::draw_mask(s, &t.mask, t.color, clip),
            }
        }
        if self.is_search_edit(i) && self.quick_search_for(self.search_target_of(i)).focused {
            self.render_search_caret(i, s, clip);
        }
        // TextDisplay mit 2 Einzelbildern: keine Abdeckung mit Bild 2 (`skin-text.md` §6 laut
        // Hilfe) – AIMP zeigt laut `skin-data-providers.md` §10 v0.11 nur Bild 0
        // [Übergangslösung, Rückfrage 71]
    }
}

impl Form {
    /// Einzelbildbreite der Textur eines `Rating`-Steuerelements (`skin-layout.md` v0.17
    /// §7.15); `None` für andere Objekte oder ohne Textur.
    fn rating_frame_width(&self, i: usize) -> Option<i32> {
        let n = &self.nodes[i];
        if n.kind != NodeKind::Control || !n.class.eq_ignore_ascii_case("Rating") {
            return None;
        }
        let tex = self.texture_of(i)?;
        let r = self.image_named(&tex.image)?.frame_rect(0)?;
        (r.width > 0).then_some(r.width as i32)
    }

    /// Textur `tex` als Bild, eingefärbt nach ihren Angaben.
    fn tinted_image(&self, tex: &ResolvedTexture) -> Option<std::borrow::Cow<'_, SkinImage>> {
        let img = self.image_named(&tex.image)?;
        Some(match self.tint_color(tex) {
            Some((mode, color)) => std::borrow::Cow::Owned(tint_image(img, mode, color)),
            None => std::borrow::Cow::Borrowed(img),
        })
    }

    /// Position p (0…1) eines Schiebereglers aus seinem `Action`-Binding im Ruhezustand
    /// (`skin-data-providers.md` §10 v0.16); ohne Binding oder unbekannt 0 [UNBESTÄTIGT].
    pub fn slider_position(&self, i: usize) -> f64 {
        if let Some(v) = self.nodes[i].drag_value {
            return v.clamp(0.0, 1.0);
        }
        self.nodes[i]
            .bindings
            .iter()
            .filter(|b| b.target_pin.eq_ignore_ascii_case("Action"))
            .find_map(|b| self.pin_source.slider_position(&b.source, &b.source_pin))
            .unwrap_or(0.0)
            .clamp(0.0, 1.0)
    }

    /// `SliderMasked`: Wert aus der Wertekarte (letztes Einzelbild) an der Stelle (`x`, `y`)
    /// (`ui-behaviour.md` v0.3 §2.3): p = g / 255, g = Rot-Anteil; `None` außerhalb der Karte,
    /// bei Alpha 0 oder ohne Karte (nur ein Einzelbild). Die Karte wird wie das Element auf
    /// dessen Rechteck abgebildet; teilweise durchsichtige Pixel zählen wie deckend
    /// (Grauwert ohne Vormultiplikation) [UNBESTÄTIGT].
    pub fn slider_masked_value_at(&self, i: usize, x: i32, y: i32) -> Option<f64> {
        let r = self.nodes[i].rect;
        if r.w <= 0 || r.h <= 0 || !r.contains(x, y) {
            return None;
        }
        let tex = self.texture_of(i)?;
        let img = self.image_named(&tex.image)?;
        let frames = img.frame_count();
        if frames < 2 {
            return None;
        }
        let fr = img.frame_rect(frames - 1)?;
        let px = img.pixels.as_ref()?;
        let mx = fr.x + ((x - r.x) as u32 * fr.width) / r.w as u32;
        let my = fr.y + ((y - r.y) as u32 * fr.height) / r.h as u32;
        let [_, _, red, alpha] = px.pixel(mx, my)?;
        if alpha == 0 {
            return None;
        }
        let g = (u32::from(red) * 255 / u32::from(alpha)).min(255);
        Some(f64::from(g) / 255.0)
    }

    /// `Slider`, `SliderMasked` (`skin-layout.md` v0.18 §7.16) und `CoverArtDisplay` ohne
    /// Cover (§7.17) im Ruhebild.
    fn render_slider_or_cover(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        let r = n.rect;
        if n.class.eq_ignore_ascii_case("CoverArtDisplay") {
            self.render_cover(i, s, clip);
            return;
        }
        let Some(tex) = self.texture_of(i) else {
            return;
        };
        let Some(img) = self.tinted_image(&tex) else {
            return;
        };
        let frames = img.frame_count().max(1);
        let p = self.slider_position(i);
        if n.class.eq_ignore_ascii_case("SliderMasked") {
            draw_skin_image(s, &img, slider_masked_frame(p, frames), r, clip);
            return;
        }
        let vertical = self.slider_vertical(i);
        let seg = props::value(&n.properties, "Segmentation")
            .and_then(props::parse_int)
            .filter(|&v| v > 1);
        let thumb = self.slider_thumb_image(i);
        // Schieberlage
        let thumb_rect = self.slider_thumb_rect(i);
        // Balance (v0.22): keine Bahn; links der Mitte Ausschnitt aus Einzelbild 0, rechts aus
        // Einzelbild 1, jeweils von der Mitte bis zur Schiebermitte; dann der Schieber
        if !vertical && self.slider_from_middle(i) {
            let end = match &thumb_rect {
                Some(t) => t.x + t.w / 2,
                None => r.x + (p * f64::from(r.w)).floor() as i32,
            };
            if (p - 0.5).abs() >= 1e-9 {
                // ungerade Breite: die mittlere Spalte gehört zu beiden Seiten (121 → links bis
                // x 60, rechts ab x 60; Rückfrage 180)
                let (area, frame) = if p < 0.5 {
                    let mid = r.x + (r.w + 1) / 2;
                    (Rect::new(end, r.y, mid - end, r.h), 0)
                } else {
                    let mid = r.x + r.w / 2;
                    (Rect::new(mid, r.y, end - mid, r.h), frames.min(2) - 1)
                };
                let c = area.intersect(clip);
                if c.w > 0 && c.h > 0 {
                    draw_skin_image(s, &img, frame, r, &c);
                }
            }
            if let (Some(im), Some(t)) = (&thumb, thumb_rect) {
                draw_skin_image(s, im, 0, t, clip);
            }
            return;
        }
        // 1. Bahn
        draw_skin_image(s, &img, 0, r, clip);
        // 2. Fortschritt (Einzelbild 1), nur mit mindestens 2 Einzelbildern
        if frames >= 2 {
            let area = if vertical {
                let mut len = (p * f64::from(r.h)).floor() as i32;
                if let Some(sg) = seg {
                    len = len / sg * sg;
                }
                Rect::new(r.x, r.bottom() - len, r.w, len)
            } else {
                let end = match &thumb_rect {
                    Some(t) => t.x + t.w / 2,
                    // `skin-layout.md` v0.19 §7.16: ohne Schieber ⌊p · W⌋ (abgeschnitten)
                    None => r.x + (p * f64::from(r.w)).floor() as i32,
                };
                Rect::new(r.x, r.y, end - r.x, r.h)
            };
            let c = area.intersect(clip);
            if c.w > 0 && c.h > 0 {
                draw_skin_image(s, &img, 1, r, &c);
            }
        }
        // 3. Schieber
        if let (Some(im), Some(t)) = (&thumb, thumb_rect) {
            draw_skin_image(s, im, 0, t, clip);
        }
    }

    /// Fortschritt von der Mitte (`skin-layout.md` v0.21/v0.22 §7.16): Regler an `prvBalance`
    /// (symmetrischer Bereich), unabhängig vom Füllmodus [UNBESTÄTIGT, Vorschlag der Spec].
    /// Waagerecht ohne Bahn: links der Mitte aus Einzelbild 0, rechts aus Einzelbild 1 (v0.22).
    fn slider_from_middle(&self, i: usize) -> bool {
        self.nodes[i].bindings.iter().any(|b| {
            b.target_pin.eq_ignore_ascii_case("Action")
                && b.source.trim().eq_ignore_ascii_case("prvBalance")
        })
    }

    /// BUG-133 (`skin-kompatibilitaet.md` K10): Farbe `group.name` eines Objekts, z. B.
    /// `Waveform.Color` – als Unterelement der Gruppe oder flach (`Waveform.Color` mit Wert bzw.
    /// `Waveform.Color.Value`/`.ID`).
    pub fn group_color(&self, i: usize, group: &str, name: &str) -> Option<u32> {
        let props = &self.nodes[i].properties;
        let eq = |e: &Element, n: &str| {
            e.name == "property"
                && e.get_attr("name")
                    .is_some_and(|x| x.eq_ignore_ascii_case(n))
        };
        let dotted = format!("{group}.{name}");
        let el = props::find(props, group)
            .and_then(|g| g.children.iter().find(|c| eq(c, name)))
            .or_else(|| props::find(props, &dotted))
            .cloned()
            .or_else(|| {
                // flache Unterwerte → wie ein Element mit Unterwerten lesen
                let mut e = Element::new("property").attr("name", name);
                for sub in ["Value", "ID"] {
                    if let Some(v) = props::value(props, &format!("{dotted}.{sub}")) {
                        e = e.child(Element::new("property").attr("name", sub).attr("value", v));
                    }
                }
                (!e.children.is_empty()).then_some(e)
            })?;
        let c = ColorRef::parse_property(&el, &mut Vec::new())?;
        self.resources.resolve_color(&c)
    }

    /// BUG-133: `SeekBar` im Wellenform-Modus – Binding auf den Eingang `Waveform` und ein
    /// Titel geladen (`prvPlayerState.State` ≠ 0).
    pub fn seek_waveform_mode(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.class.eq_ignore_ascii_case("SeekBar")
            && n.bindings
                .iter()
                .any(|b| b.target_pin.eq_ignore_ascii_case("Waveform"))
            && self
                .pin_value("prvPlayerState", "State")
                .is_some_and(|v| v.as_int() != 0)
    }

    /// BUG-133 (K10, Antwort 568: Farben `Waveform.*` und `Waveform.Offsets` bestätigt):
    /// Wellenform-Leiste ohne Wellenform-Daten wie die
    /// Referenz vor dem Einlesen – Fläche in `Waveform.Color`, Fortschritt ⌊p · W⌋ in
    /// `Waveform.ColorProgress`, innerhalb von `Waveform.Offsets` (l, o, r, u); das Bild
    /// (`Skin`/`SkinThumb`) kommt wie sonst darüber.
    fn render_seek_waveform(&self, i: usize, s: &mut Surface, clip: &Rect) {
        if !self.seek_waveform_mode(i) {
            return;
        }
        let off = props::value(&self.nodes[i].properties, "Waveform.Offsets")
            .or_else(|| {
                props::find(&self.nodes[i].properties, "Waveform")
                    .and_then(|g| {
                        g.children.iter().find(|c| {
                            c.get_attr("name")
                                .is_some_and(|n| n.eq_ignore_ascii_case("Offsets"))
                        })
                    })
                    .and_then(|e| e.get_attr("value"))
            })
            .and_then(props::parse_list::<4>)
            .unwrap_or([0; 4]);
        let r = shrink(self.nodes[i].rect, off);
        if let Some(c) = self.group_color(i, "Waveform", "Color") {
            s.fill_rect(r, Pargb::from_argb(c), clip);
        }
        if let Some(c) = self.group_color(i, "Waveform", "ColorProgress") {
            let w = (self.slider_position(i) * f64::from(r.w)).floor() as i32;
            s.fill_rect(Rect::new(r.x, r.y, w, r.h), Pargb::from_argb(c), clip);
        }
    }

    /// Senkrechter `Slider`: `Orientation` = oVertical bzw. ohne Angabe W < H
    /// [UNBESTÄTIGT: Erkennung, Rückfrage 125]; `SeekBar` immer waagerecht.
    pub(crate) fn slider_vertical(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        if n.class.eq_ignore_ascii_case("SeekBar") {
            return false;
        }
        match props::value(&n.properties, "Orientation") {
            Some(v) => v.trim().eq_ignore_ascii_case("oVertical"),
            None => n.rect.w < n.rect.h,
        }
    }

    /// Bild `SkinThumb` eines Schiebereglers (eingefärbt).
    fn slider_thumb_image(&self, i: usize) -> Option<std::borrow::Cow<'_, SkinImage>> {
        self.texture_prop(i, "SkinThumb")
            .and_then(|t| self.tinted_image(&t))
            .filter(|im| im.frame_rect(0).is_some())
    }

    /// Größe (tw, th) des Schiebers (Einzelbild 0 von `SkinThumb`); `None` ohne Schieber.
    pub fn slider_thumb_size(&self, i: usize) -> Option<(i32, i32)> {
        let f = self.slider_thumb_image(i)?.frame_rect(0)?;
        Some((f.width as i32, f.height as i32))
    }

    /// Lage des Schiebers eines `Slider`/`SeekBar` bei der aktuellen Position
    /// (`skin-layout.md` §7.16): x = X + round(p · (W − tw)), senkrecht von unten.
    pub fn slider_thumb_rect(&self, i: usize) -> Option<Rect> {
        let (tw, th) = self.slider_thumb_size(i)?;
        let r = self.nodes[i].rect;
        let p = self.slider_position(i);
        Some(if self.slider_vertical(i) {
            let y = r.y + ((1.0 - p) * f64::from(r.h - th)).round() as i32;
            Rect::new(r.x + (f64::from(r.w - tw) / 2.0).round() as i32, y, tw, th)
        } else {
            let x = r.x + (p * f64::from(r.w - tw)).round() as i32;
            Rect::new(x, r.y + (f64::from(r.h - th) / 2.0).round() as i32, tw, th)
        })
    }

    /// Quelle eines `Rating`: Binding auf `DisplayValue` (Quelle, Pin), z. B.
    /// (`prvPlayingFileInfo`, `Mark`).
    pub fn rating_binding(&self, i: usize) -> Option<(String, String)> {
        self.nodes[i]
            .bindings
            .iter()
            .find(|b| b.target_pin.eq_ignore_ascii_case("DisplayValue"))
            .map(|b| (b.source.clone(), b.source_pin.clone()))
    }

    /// Zustand eines `Rating` (`skin-layout.md` v0.23 §7.20): (verfügbar, Wert 0…5).
    /// Verfügbar, wenn `MarkAvailable` der Quelle wahr ist; ohne Binding nicht verfügbar.
    pub fn rating_state(&self, i: usize) -> (bool, u8) {
        let Some((source, pin)) = self.rating_binding(i) else {
            return (false, 0);
        };
        let available = self
            .pin_source
            .builtin(&source, "MarkAvailable")
            .is_some_and(|v| v.is_true());
        let class = self.object_class(&source);
        let value = match self.pin_source.display_value(&source, class, &pin) {
            Some(TextValue::Number(n)) => n.clamp(0, 5) as u8,
            Some(TextValue::Text(t)) => t.trim().parse::<i64>().map_or(0, |n| n.clamp(0, 5) as u8),
            _ => 0,
        };
        (available, value)
    }

    /// Stern (1…5) eines `Rating` unter der Stelle `x`; `None` außerhalb der Sterne.
    pub fn rating_star_at(&self, i: usize, x: i32, y: i32) -> Option<u8> {
        let fw = self.rating_frame_width(i)?;
        let r = self.nodes[i].rect;
        if !r.contains(x, y) || fw <= 0 {
            return None;
        }
        let k = (x - r.x) / fw;
        (0..5).contains(&k).then(|| k as u8 + 1)
    }

    /// `CoverArtDisplay` (`skin-layout.md` §7.17, W3): mit Cover das Bild eingepasst in die
    /// Fläche ohne `ContentOffsets` (Seitenverhältnis, mittig, gefiltert), sonst der
    /// Platzhalter (Einzelbild 0 von `Skin`); hat `Skin` 3 Einzelbilder, darüber Einzelbild 2
    /// (Glanz/Rahmen) [UNBESTÄTIGT mit Cover, Rückfrage 226].
    fn render_cover(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        let r = n.rect;
        let img = self.texture_of(i).and_then(|t| self.tinted_image(&t));
        match self.cover_of(i) {
            Some(cover) => {
                let o = props::value(&n.properties, "ContentOffsets")
                    .and_then(props::parse_list::<4>)
                    .unwrap_or([0; 4]);
                let area = Rect::new(r.x + o[0], r.y + o[1], r.w - o[0] - o[2], r.h - o[1] - o[3]);
                cover.draw_fit(s, area, &clip.intersect(&r));
            }
            None => {
                if let Some(img) = &img {
                    draw_skin_image(s, img, 0, r, clip);
                }
            }
        }
        if let Some(img) = img.as_ref().filter(|m| m.frame_count() == 3) {
            draw_skin_image(s, img, 2, r, clip);
        }
    }

    /// Cover eines `CoverArtDisplay` (W3): Bild der Quelle seines `DisplayValue`-Bindings
    /// (`<Quelle>.CoverArt`).
    pub fn cover_of(&self, i: usize) -> Option<std::sync::Arc<jam_render::ScaledImage>> {
        let b = self.nodes[i]
            .bindings
            .iter()
            .find(|b| b.target_pin.eq_ignore_ascii_case("DisplayValue"))?;
        self.pin_source.cover(&b.source)
    }

    /// Ist `i` ein `Rating`?
    pub fn is_rating(&self, i: usize) -> bool {
        self.rating_frame_width(i).is_some()
    }

    /// `Rating` (`skin-layout.md` v0.17 §7.15, v0.23 §7.20): fünf Sterne nebeneinander, links
    /// am Element beginnend, Höhe des Elements; Einzelbild je Stern nach [`rating_frame`].
    fn render_rating(&self, i: usize, fw: i32, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        let Some(tex) = self.texture_of(i) else {
            return;
        };
        let Some(img) = self.image_named(&tex.image) else {
            return;
        };
        let tinted;
        let img = match self.tint_color(&tex) {
            Some((mode, color)) => {
                tinted = tint_image(img, mode, color);
                &tinted
            }
            None => img,
        };
        let frames = img.frame_count().max(1);
        let (available, value) = self.rating_state(i);
        for k in 0..5u8 {
            let r = Rect::new(n.rect.x + i32::from(k) * fw, n.rect.y, fw, n.rect.h);
            let f = rating_frame(k, available, value, n.rating_hover, frames);
            draw_skin_image(s, img, f, r, clip);
        }
    }
}

/// Einzelbild des Sterns `k` (0…4) eines `Rating` (`skin-layout.md` v0.23 §7.20, Vorschlag):
/// 0 = nicht verfügbar; sonst 1 = gesetzt (k < Wert), 2 = nicht gesetzt; mit Vorschlag der
/// Maus (`hover` Sterne) die Sterne darunter als 3 (falls vorhanden, sonst 1). Begrenzt auf
/// die vorhandenen Einzelbilder.
pub fn rating_frame(k: u8, available: bool, value: u8, hover: Option<u8>, frames: u32) -> u32 {
    let f = if !available {
        0
    } else if let Some(h) = hover {
        match (k < h, frames >= 4) {
            (true, true) => 3,
            (true, false) => 1,
            _ => 2,
        }
    } else if k < value {
        1
    } else {
        2
    };
    f.min(frames.saturating_sub(1))
}

/// Schattenzuschlag Z der Button-Kürzung (`skin-text.md` §5 v0.18): Z = 2·Size, bei Blur > 0
/// zusätzlich 2·(Size + ⌈Blur/8⌉); ohne Schatten 0. Alle Richtungen wie `mzClient`
/// [UNBESTÄTIGT].
/// Ende von `txt`, das in `width` passt (eingegebener Suchtext, V4): vorn so viele Zeichen
/// weg wie nötig.
fn search_tail(txt: &str, width: i32, measure: &dyn Fn(&str) -> Option<i32>) -> String {
    let mut start = 0;
    while start < txt.len() && measure(&txt[start..]).is_some_and(|m| m > width) {
        start += txt[start..].chars().next().map_or(1, char::len_utf8);
    }
    txt[start..].to_owned()
}

fn button_shadow_allowance(sh: Option<&ShadowStyle>) -> i32 {
    sh.map_or(0, |sh| {
        let size = sh.size.max(0);
        let blur = sh.blur.max(0);
        let mut z = 2 * size;
        if blur > 0 {
            z += 2 * (size + (blur + 7) / 8);
        }
        z
    })
}

impl Form {
    /// Einfärbung einer Textur (`skin-resources.md` §4.3): Modus und aufgelöste Farbe von
    /// `ColorID`. `None` = unverändert (keine Farbe oder unbekannter Modus).
    fn tint_color(&self, tex: &ResolvedTexture) -> Option<(TintMode, u32)> {
        let color = self.resources.color(tex.color_id()?)?;
        // unbekannter Modus (z. B. 3): Bild unverändert [UNBESTÄTIGT, Rückfrage 42]
        let mode = TintMode::from_code(tex.color_mode())?;
        Some((mode, color))
    }
}

/// Eingefärbte Kopie eines Skin-Bildes.
impl Form {
    /// Text von Objekt `i` im Ruhezustand (`skin-text.md` §1): `Button.Caption`, wörtliche
    /// `TextDisplay`-Vorlagen ohne Makro; `@Lng:N;` ersetzt.
    pub fn text_of(&self, i: usize) -> Option<String> {
        let n = &self.nodes[i];
        if n.kind != NodeKind::Control {
            return None;
        }
        // `skin-list-controls.md` §2.1: leeres Suchfeld zeigt den Hinweistext (`english`),
        // mit Eingabefokus nichts (nur die Schreibmarke); sonst den Suchtext (§3.8, V4)
        if n.class.eq_ignore_ascii_case("SearchEdit") {
            let q = self.quick_search_for(self.search_target_of(i));
            return match (q.text.is_empty(), q.focused) {
                (true, false) => Some(crate::uitext::ui_texts().search_hint.clone()),
                (true, true) => None,
                (false, _) => Some(q.text.clone()),
            };
        }
        let raw = if n.class.eq_ignore_ascii_case("Button") {
            // gebundener `DisplayValue` als Beschriftung statt `Caption`
            // (`skin-data-providers.md` §10 v0.10 [UNBESTÄTIGT: Vorrang])
            if let Some(t) = self.bound_display_value(i) {
                return (!t.is_empty()).then_some(t);
            }
            props::value(&n.properties, "Caption")?
        } else if n.class.eq_ignore_ascii_case("TextDisplay")
            || n.class.eq_ignore_ascii_case("TextDisplayEx")
        {
            // gebundener `DisplayValue` (`skin-text.md` §1.2 v0.7): ohne Wert leer, sonst
            // Vorlage mit `%v`/`%time` oder ohne Vorlage die Grundform des Werts
            if let Some(b) = n
                .bindings
                .iter()
                .rev()
                .find(|b| b.target_pin.eq_ignore_ascii_case("DisplayValue"))
            {
                let template = props::value(&n.properties, "Template")
                    .map(|t| self.localization.localize(t))
                    .unwrap_or_default();
                // v0.8: Vorlage ohne Makro (nach `@Lng`) wird immer angezeigt
                if !template.is_empty() && !text::has_macro(&template) {
                    return Some(template);
                }
                // Provider des Skins (§9.1 v0.12, z. B. Concatenator) vor den eingebauten
                let from_provider = self.skin_provider(&b.source).and_then(|p| {
                    let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
                    self.provider_output(p, &b.source_pin, &snapshot, 0)
                });
                let v = match from_provider {
                    Some(ExprValue::Int(k)) => TextValue::Number(k),
                    Some(other) => TextValue::Text(other.to_string()),
                    None => self.pin_source.display_value(
                        &b.source,
                        self.object_class(&b.source),
                        &b.source_pin,
                    )?,
                };
                // BUG-131: `TextFormat` am Link – Vorlage auf den Quellwert, danach `Template`
                let v = match &b.text_format {
                    Some(fmt) => TextValue::Text(template::render(fmt, &v)),
                    None => v,
                };
                let t = if template.is_empty() {
                    v.display()
                } else {
                    template::render(&template, &v)
                };
                return (!t.is_empty()).then_some(t);
            }
            let t = props::value(&n.properties, "Template")?;
            if text::has_macro(t) {
                return None;
            }
            t
        } else {
            return None;
        };
        let t = self.localization.localize(raw);
        (!t.is_empty()).then_some(t)
    }

    /// Wert eines Bindings auf `DisplayValue` von Objekt `i` als Text (das letzte mit
    /// angebotener Quelle, wie bei `State`); Zahlen in Dezimalschreibweise.
    fn bound_display_value(&self, i: usize) -> Option<String> {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        self.nodes[i]
            .bindings
            .iter()
            .rev()
            .filter(|b| b.target_pin.eq_ignore_ascii_case("DisplayValue"))
            .find_map(|b| {
                // BUG-131: `TextFormat` – Vorlage auf den Anzeigewert der Quelle
                if let Some(fmt) = &b.text_format {
                    if let Some(tv) = self.pin_source.display_value(
                        &b.source,
                        self.object_class(&b.source),
                        &b.source_pin,
                    ) {
                        return Some(crate::template::render(fmt, &tv));
                    }
                }
                self.source_value(&b.source, &b.source_pin, &snapshot)
                    .map(|v| match b.apply(v) {
                        ExprValue::Text(t) => t,
                        ExprValue::Int(n) => n.to_string(),
                        ExprValue::Float(f) => f.to_string(),
                    })
                    // BUG-006: Ruhetexte (`skin-text.md` §1.2, z. B.
                    // `prvPlaylistManager.ActivePlaylistName` = `Default`) gelten auch für den
                    // `DisplayValue` eines Buttons (`skin-data-providers.md` §10)
                    .or_else(|| {
                        self.pin_source
                            .display_value(&b.source, self.object_class(&b.source), &b.source_pin)
                            .map(|t| t.display())
                    })
            })
    }

    /// Schriftangabe des Texts von Objekt `i` (`skin-text.md` §2): `TextDisplay` → `Font`,
    /// `Button` → `Fonts` im Zustand `Normal` bzw. `Disabled` (fehlt er: `Normal`).
    pub fn text_font_of(&self, i: usize) -> FontSpec {
        let n = &self.nodes[i];
        if n.class.eq_ignore_ascii_case("Button") {
            let Some(fonts) = props::find(&n.properties, "Fonts") else {
                return FontSpec::default();
            };
            let state = |name: &str| {
                fonts.children_named("property").find(|c| {
                    c.get_attr("name")
                        .is_some_and(|x| x.eq_ignore_ascii_case(name))
                })
            };
            let el = if n.available {
                state("Normal")
            } else {
                state("Disabled").or_else(|| state("Normal"))
            };
            el.map(|e| self.resources.resolve_font(e))
                .unwrap_or_default()
        } else {
            self.font_of(i, "Font").unwrap_or_default()
        }
    }

    /// Textrechteck (`skin-text.md` §5): Elementrechteck minus Content Offsets der Textur.
    pub fn text_rect(&self, i: usize) -> Rect {
        let r = self.nodes[i].rect;
        let Some(img) = self.texture_of(i).and_then(|t| self.image_named(&t.image)) else {
            return r;
        };
        let c = img.layout.map(|l| l.content_offsets).unwrap_or_default();
        Rect::new(
            r.x + c.left,
            r.y + c.top,
            (r.w - c.left - c.right).max(0),
            (r.h - c.top - c.bottom).max(0),
        )
    }

    /// Setzt den Text von Objekt `i` (§4–§6); `None` ohne Text oder ohne Schrift.
    pub fn text_layout(&self, i: usize) -> Option<(String, TextLayout)> {
        let txt = self.text_of(i)?;
        self.text_layout_with(i, txt)
    }

    /// Wie [`Form::text_layout`] mit vorgegebenem Text.
    pub(super) fn text_layout_with(&self, i: usize, txt: String) -> Option<(String, TextLayout)> {
        self.text_layout_at(i, txt, None, false)
    }

    /// Gesetzte Texte von Objekt `i` in Zeichenreihenfolge: mehrzeiliger Text in einem
    /// `LayoutScrollView` je Zeile (W4), sonst wie [`Form::text_layout`].
    pub fn text_layouts(&self, i: usize) -> Vec<(String, TextLayout)> {
        let Some(txt) = self.text_of(i) else {
            return Vec::new();
        };
        // BUG-127: BB-Codes (Farbe, Verweise, MultiLine)
        if let Some(p) = self.rich_pieces(i, &txt, self.text_rect(i)) {
            return p.into_iter().map(|p| (p.text, p.layout)).collect();
        }
        if let Some(lines) = self.scroll_text_layouts(i, &txt) {
            return lines;
        }
        self.text_layout_with(i, txt).into_iter().collect()
    }

    /// Wie [`Form::text_layout_with`]; `line` ersetzt das Textrechteck (eine Zeile, W4).
    pub(super) fn text_layout_at(
        &self,
        i: usize,
        txt: String,
        line: Option<Rect>,
        bold: bool,
    ) -> Option<(String, TextLayout)> {
        let n = &self.nodes[i];
        let mut f = self.text_font_of(i);
        if bold {
            let st = f.style.unwrap_or_default();
            f.style = Some(crate::resources::FontStyle { bold: true, ..st });
        }
        let button = n.class.eq_ignore_ascii_case("Button");
        let search = n.class.eq_ignore_ascii_case("SearchEdit");
        let halign = if search {
            // `skin-list-controls.md` §2.2: `TextAlign`, Vorgabe links
            props::value(&n.properties, "TextAlign")
                .and_then(HAlign::parse)
                .unwrap_or(HAlign::Left)
        } else {
            props::value(&n.properties, "Alignment")
                .and_then(HAlign::parse)
                .unwrap_or(if button { HAlign::Center } else { HAlign::Left })
        };
        let valign = if search {
            VAlign::Center
        } else {
            props::value(&n.properties, "AlignmentVertical")
                .and_then(VAlign::parse)
                .unwrap_or(VAlign::Center)
        };
        let hint_shown = search
            && self
                .quick_search_for(self.search_target_of(i))
                .text
                .is_empty();
        if hint_shown {
            // Hinweistext: `HintTextColor`, wenn sein Alpha > 0 ist, sonst die Schriftfarbe
            // (§2.2); Alpha wirkt als Deckkraft
            let hint = props::find(&n.properties, "HintTextColor")
                .and_then(|p| ColorRef::parse_property(p, &mut Vec::new()))
                .and_then(|c| self.resources.resolve_color(&c))
                .filter(|c| c >> 24 != 0);
            if hint.is_some() {
                f.color = hint;
            }
        }
        let mut style = self.make_style(&f, halign, valign);
        // einfarbiges Hinting-Ziel nur für Textanzeigen (`skin-text.md` §6 v0.17)
        style.mono_hinting = n.class.eq_ignore_ascii_case("TextDisplay")
            || n.class.eq_ignore_ascii_case("TextDisplayEx");
        // SearchEdit: Schriftsuche ohne eingebettete Schriften (`skin-list-controls.md`
        // v0.10 §2.4); Glättung nach `gasp` der gewählten Schrift, Hinting-Ziel glatt
        if search {
            style.embedded_fonts = false;
        }
        let rect = line.unwrap_or_else(|| self.text_rect(i));
        // Hinweistext wie der Reitertext gekürzt, mit „…“ (U+2026, v0.10 §2.2), dann auf das
        // Textrechteck beschnitten
        let mut single_overflow = false;
        let txt = if hint_shown {
            tabs::ellipsize_with(&txt, rect.w, "\u{2026}", &|s| {
                text::measure(&self.fonts, &style, s)
            })
        } else if search {
            // Suchtext: zu breit → das Ende bleibt sichtbar (V4, Vorschlag)
            search_tail(&txt, rect.w, &|s| text::measure(&self.fonts, &style, s))
        } else if button {
            // Button-Beschriftung (`skin-text.md` §5 v0.18): gekürzt mit „…“ (U+2026) bei
            // Platzbedarf P = M + Schattenzuschlag Z
            let z = button_shadow_allowance(style.shadow.as_ref());
            let need = |s: &str| text::measure(&self.fonts, &style, s).map(|m| m + z);
            if txt.trim().chars().count() == 1 {
                // R2b (`skin-text.md` §5 v0.21, Abweichung von der Referenzumgebung): ein
                // einzelnes Zeichen nie kürzen; passt es nicht, mittig zeichnen und am Rand
                // beschneiden (Schatten, soweit er hineinpasst)
                single_overflow = need(&txt).is_some_and(|p| p > rect.w);
                txt
            } else {
                tabs::ellipsize_with(&txt, rect.w, "\u{2026}", &need)
            }
        } else {
            txt
        };
        let mut layout = text::layout_text(&self.fonts, &style, &txt, rect, n.rect)?;
        if single_overflow {
            // R2b: das Zeichen (Vorschub) mittig im Textrechteck, beschnitten auf dieses
            let want = rect.x + (rect.w - layout.advance).div_euclid(2);
            let dx = want - layout.pen;
            if dx != 0 {
                let moved = Rect::new(rect.x + dx, rect.y, rect.w, rect.h);
                layout = text::layout_text_in(&self.fonts, &style, &txt, moved, rect, n.rect)?;
            }
        }
        Some((txt, layout))
    }

    /// Schriftangabe → Satzangaben (§2–§6).
    fn make_style(&self, f: &FontSpec, halign: HAlign, valign: VAlign) -> TextStyle {
        let st = f.style.unwrap_or_default();
        // Schatten, wenn eine Schattenfarbe gesetzt ist; Size ohne Angabe 1 [UNBESTÄTIGT]
        let shadow = f.shadow.color.map(|color| ShadowStyle {
            color,
            size: f.shadow.size.unwrap_or(1),
            blur: f.shadow.blur.unwrap_or(0),
            direction: match f.shadow.offset {
                Some((dx, dy)) => ShadowDir::Offset(dx, dy),
                None => ShadowDir::parse(f.shadow.direction.as_deref()),
            },
        });
        // Ohne Name: Liberation Sans im verlangten Stil (`skin-text.md` §2.2 v0.16)
        TextStyle {
            family: f
                .name
                .clone()
                .unwrap_or_else(|| text::DEFAULT_FONT_NAME.to_owned()),
            height: f
                .height
                .filter(|&h| h != 0)
                .unwrap_or(text::DEFAULT_FONT_HEIGHT),
            // ohne Farbe schwarz [UNBESTÄTIGT, Rückfrage 60]
            color: f.color.unwrap_or(0xFF00_0000),
            bold: st.bold,
            italic: st.italic,
            underline: st.underline,
            strikeout: st.strikeout,
            shadow,
            halign,
            valign,
            // Schriftangabe ohne Name: keine Bitmaps (`skin-text.md` §6 v0.5)
            bitmaps: f.name.is_some(),
            // je Element (`skin-text.md` §6 v0.17), gesetzt in `text_layout`
            mono_hinting: false,
            embedded_fonts: true,
            smooth: false,
        }
    }

    /// Alle Texte, die [`Form::render`] zeichnet, in Zeichenreihenfolge, beschnitten wie beim
    /// Zeichnen auf das Wurzelrechteck (§7). Texte eingebetteter Formulare liefert deren
    /// [`Form::texts_in`] mit dem Rechteck des Dock-Bereichs.
    pub fn texts(&self) -> Vec<TextItem> {
        self.texts_in(self.nodes[0].rect)
    }

    /// Rechteckliste für `skin-render --dump-rects`: je Objekt `item|control Klasse „Name“
    /// (x,y,b,h)` (Einrückung = Tiefe), darunter je gezeichnetem Text `text „…“ (x,y,b,h)`
    /// mit dem Hüllrechteck der Tinte (`skin-text.md` §7) und die Objekte eingebetteter
    /// Formulare (§7.12, unbeschnitten).
    pub fn dump_rects(&self) -> String {
        let mut out = String::new();
        self.dump_into(&mut out, 0, self.nodes[0].rect);
        out
    }

    fn dump_into(&self, out: &mut String, indent: usize, clip: Rect) {
        use std::fmt::Write;
        let texts = self.texts_in(clip);
        for (i, n) in self.nodes.iter().enumerate() {
            let kind = match n.kind {
                NodeKind::Background => "item",
                NodeKind::Control => "control",
            };
            let r = n.rect;
            let _ = writeln!(
                out,
                "{}{kind} {} „{}“ ({},{},{},{}){}",
                "  ".repeat(indent + n.depth),
                // verknüpfte Listen als `link:<Name>` (`skin-list-controls.md` v0.3)
                match (&n.link, n.class.is_empty()) {
                    (Some(l), true) => format!("link:{l}"),
                    (_, true) => "-".to_owned(),
                    _ => n.class.clone(),
                },
                n.name.as_deref().unwrap_or(""),
                r.x,
                r.y,
                r.w,
                r.h,
                if n.visible { "" } else { " unsichtbar" }
            );
            // Teilerspur eines SplitView als eigene Zeile (§7.14)
            if let Some(sp) = n.splitter.filter(|_| n.visible) {
                let _ = writeln!(
                    out,
                    "{}splitter ({},{},{},{})",
                    "  ".repeat(indent + n.depth + 1),
                    sp.x,
                    sp.y,
                    sp.w,
                    sp.h
                );
            }
            for t in texts.iter().filter(|t| t.node == i) {
                if let Some(ink) = t.layout.ink() {
                    let _ = writeln!(
                        out,
                        "{}text „{}“ ({},{},{},{}){}",
                        "  ".repeat(indent + n.depth + 1),
                        t.text,
                        ink.x,
                        ink.y,
                        ink.w,
                        ink.h,
                        if t.layout.bitmap { " bitmap" } else { "" }
                    );
                }
            }
            // eingebettetes Formular: seine Wurzel `layout` eine Ebene unter dem Dock-Bereich
            if let Some(f) = self.docked_form(i).filter(|_| n.visible) {
                f.dump_into(out, indent + n.depth + 1, clip.intersect(&r));
            }
        }
    }

    /// Wie [`Form::texts`], beschnitten auf `clip`.
    pub fn texts_in(&self, clip: Rect) -> Vec<TextItem> {
        let mut out = Vec::new();
        self.collect_texts(0, &clip, &mut out);
        out
    }

    fn collect_texts(&self, i: usize, clip: &Rect, out: &mut Vec<TextItem>) {
        let n = &self.nodes[i];
        if !n.visible || clip.is_empty() {
            return;
        }
        for (text, mut layout) in self.text_layouts(i) {
            layout.clip_to(clip);
            out.push(TextItem {
                node: i,
                text,
                layout,
            });
        }
        // Laufschrift (`skin-displays.md` §4): je sichtbare Kopie eine Zeile
        if self.is_running_line(i) {
            for (text, layout) in self.running_layouts(i, clip) {
                out.push(TextItem {
                    node: i,
                    text,
                    layout,
                });
            }
        }
        // Beschriftungen der Registerkarten in Zeichenreihenfolge (`skin-list-controls.md` §4)
        if n.kind == NodeKind::Control {
            let tab_texts = self.tabs(i).into_iter().filter_map(|t| t.text);
            // Spaltenköpfe und `*` der Listen (`skin-list-controls.md` v0.3 §3)
            for (text, mut layout) in tab_texts.chain(self.list_texts(i)) {
                layout.clip_to(clip);
                out.push(TextItem {
                    node: i,
                    text,
                    layout,
                });
            }
        }
        let child_clip = self.child_clip(i, clip);
        for list in [&n.items, &n.controls] {
            let mut order: Vec<usize> = list.clone();
            order.sort_by_key(|&c| self.nodes[c].zorder.unwrap_or(0));
            for c in order {
                self.collect_texts(c, &child_clip, out);
            }
        }
    }

    /// Bildeigenschaft `property` von Objekt `i`, aufgelöst (z. B. `SkinButtonUp`).
    fn texture_prop(&self, i: usize, property: &str) -> Option<ResolvedTexture> {
        let t = props::find(&self.nodes[i].properties, property).map(TextureRef::parse)?;
        if !t.is_set() {
            return None;
        }
        self.resources.resolve_texture(&t)
    }

    /// `ScrollBar` im Ruhebild (§7.13): Pfeilknöpfe mit Einzelbild 0 an den Enden, ein
    /// Einzelbild lang, quer auf die Leiste gestreckt [UNBESTÄTIGT]; kein Schieber (nichts zu
    /// blättern). Der Hintergrund `Skin` ist schon gezeichnet.
    fn render_scrollbar(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        let horizontal = props::value(&n.properties, "Orientation")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("oHorizontal"));
        let r = n.rect;
        let mut track = (r.y, r.bottom());
        for (property, at_start) in [("SkinButtonUp", true), ("SkinButtonDown", false)] {
            let Some(tex) = self.texture_prop(i, property) else {
                continue;
            };
            let Some(img) = self.image_named(&tex.image) else {
                continue;
            };
            let Some(fr) = img.frame_rect(0) else {
                continue;
            };
            let (fw, fh) = (fr.width as i32, fr.height as i32);
            if !horizontal {
                if at_start {
                    track.0 = r.y + fh;
                } else {
                    track.1 = r.bottom() - fh;
                }
            }
            let dst = match (horizontal, at_start) {
                (false, true) => Rect::new(r.x, r.y, r.w, fh),
                (false, false) => Rect::new(r.x, r.bottom() - fh, r.w, fh),
                (true, true) => Rect::new(r.x, r.y, fw, r.h),
                (true, false) => Rect::new(r.right() - fw, r.y, fw, r.h),
            };
            draw_skin_image_tinted(s, img, self.tint_color(&tex), 0, dst, clip);
        }
        // Schieber für eine Playlist (T4): Bindung `Playlist.Viewport` → `Action`; Länge
        // Bahn · Listenhöhe / Inhaltshöhe (mindestens ein Einzelbild hoch), nur wenn es etwas
        // zu blättern gibt (§7.13) [UNBESTÄTIGT, Rückfrage 133]
        if horizontal {
            return;
        }
        let Some(tex) = self.texture_prop(i, "SkinThumb") else {
            return;
        };
        let Some(img) = self.image_named(&tex.image) else {
            return;
        };
        if let Some((y, len)) = self.scrollbar_geometry(i).and_then(|g| g.thumb) {
            draw_skin_image(s, img, 0, Rect::new(r.x, y, r.w, len), clip);
        }
        let _ = track;
    }

    /// `ScrollBar` an einem anderen scrollbaren Bereich als der Playlist (Bindung
    /// `<Bereich>.Viewport`/`Scrolling` → `Action`), dessen Inhalt passt: nicht zeigen
    /// (Antwort zu 203–208, V4, Vorschlag Rückfrage 212). Der Bereich meldet über `Viewport`,
    /// ob er blättern kann; ohne Wert passt der Inhalt. Leisten an der Playlist bleiben nach
    /// §7.13 (Pfeile im Ruhebild beobachtet), Leisten ohne solche Bindung ebenso.
    fn scrollbar_not_needed(&self, i: usize, snapshot: &[bool]) -> bool {
        let n = &self.nodes[i];
        if n.kind != NodeKind::Control || !n.class.eq_ignore_ascii_case("ScrollBar") {
            return false;
        }
        let Some(b) = n.bindings.iter().find(|b| {
            b.target_pin.eq_ignore_ascii_case("Action")
                && ["Viewport", "Scrolling", "ScrollBarVert", "ScrollBarHorz"]
                    .iter()
                    .any(|p| b.source_pin.trim().eq_ignore_ascii_case(p))
        }) else {
            return false;
        };
        let source = b.source.trim();
        let pin = b.source_pin.trim();
        let playlist = match self.local_index(source) {
            Some(k) => self.is_playlist(k),
            None => self
                .object_class(source)
                .is_some_and(|c| c.eq_ignore_ascii_case("Playlist")),
        };
        if playlist {
            return false;
        }
        // `LayoutScrollView.ScrollBarVert` (Antwort 212) meldet sich selbst, sonst `Viewport`
        let pin = if pin.to_ascii_lowercase().starts_with("scrollbar") {
            pin
        } else {
            "Viewport"
        };
        !self
            .source_value(source, pin, snapshot)
            .is_some_and(|v| v.is_true())
    }

    /// Playlist, deren Lage die senkrechte `ScrollBar` `i` zeigt (Bindung
    /// `Playlist.Viewport` → `Action`).
    pub(in crate::form) fn scrollbar_list(&self, i: usize) -> Option<usize> {
        let n = &self.nodes[i];
        if n.kind != NodeKind::Control || !n.class.eq_ignore_ascii_case("ScrollBar") {
            return None;
        }
        if props::value(&n.properties, "Orientation")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("oHorizontal"))
        {
            return None;
        }
        n.bindings.iter().find_map(|b| {
            (b.target_pin.eq_ignore_ascii_case("Action") && is_viewport_pin(b.source_pin.trim()))
                .then(|| self.local_index(b.source.trim()))
                .flatten()
                .filter(|&k| self.is_playlist(k))
        })
    }
}

/// `Viewport` oder sein alter Name `Scrolling` (`skin-migration.md` §4.6, BUG-026).
fn is_viewport_pin(pin: &str) -> bool {
    pin.eq_ignore_ascii_case("Viewport") || pin.eq_ignore_ascii_case("Scrolling")
}

fn tint_image(img: &SkinImage, mode: TintMode, color: u32) -> SkinImage {
    let mut out = img.clone();
    if let Some(px) = &mut out.pixels {
        tint_pixels(&mut px.data, mode, color);
    }
    out
}

/// Wie [`draw_skin_image`], eingefärbt nach `tint` (BUG-141): Bei Skalierung wird zuerst die
/// passende Variante des Grundbildes gewählt und dann eingefärbt – die eingefärbte Kopie
/// selbst ist nicht im Variantenverzeichnis eingetragen.
fn draw_skin_image_tinted(
    s: &mut Surface,
    img: &SkinImage,
    tint: Option<(TintMode, u32)>,
    frame: u32,
    dst: Rect,
    clip: &Rect,
) {
    let Some((mode, color)) = tint else {
        draw_skin_image(s, img, frame, dst, clip);
        return;
    };
    if s.is_scaled() {
        if let Some((v, density)) = variant_for(img, s.scale_pct()) {
            if draw_variant(s, &tint_image(&v, mode, color), density, frame, dst, clip) {
                return;
            }
        }
    }
    draw_skin_image(s, &tint_image(img, mode, color), frame, dst, clip);
}

/// Formular `name` im Schema (`skin/forms/form`), Vergleich ohne Groß-/Kleinschreibung und
/// ohne Dateiendung.
fn schema_form<'a>(schema: &'a Element, name: &str) -> Option<&'a Element> {
    let stem = jam_skin_format::strip_extension(name);
    schema
        .children_named("forms")
        .flat_map(|f| f.children_named("form"))
        .find(|f| {
            f.get_attr("name")
                .is_some_and(|n| jam_skin_format::strip_extension(n).eq_ignore_ascii_case(stem))
        })
}

/// Zeichnet Einzelbild `frame` eines Skin-Bildes in `dst` (§4.2): Tile Areas bei `draw` Bit 2,
/// sonst 9-Slice bei Rändern A ≠ 0, sonst ganzes Einzelbild nach dem Streckmodus.
pub fn draw_skin_image(s: &mut Surface, img: &SkinImage, frame: u32, dst: Rect, clip: &Rect) {
    // D3 (`ui-scaling.md` §3.2): skaliert die passende Variante des Bildsatzes
    if s.is_scaled() {
        if let Some((v, density)) = variant_for(img, s.scale_pct()) {
            if draw_variant(s, &v, density, frame, dst, clip) {
                return;
            }
        }
    }
    let Some(px) = &img.pixels else {
        return;
    };
    let Some(view) = ImageView::new(px.width, px.height, &px.data) else {
        return;
    };
    let k = if frame < img.frame_count() { frame } else { 0 };
    let Some(fr) = img.frame_rect(k) else {
        return;
    };
    let src = Rect::new(fr.x as i32, fr.y as i32, fr.width as i32, fr.height as i32);
    // `skin-image-formats.md` §4.5 v1.5/v1.12: einfarbiges Einzelbild mit `ifam` X = Y →
    // Farbfläche über das ganze Zielrechteck, unabhängig von Streckmodus und Rändern
    if let Some(c) = colour_area(img, k, px, src) {
        s.fill_rect(dst, Pargb(c), clip);
        return;
    }
    let mode = stretch_fill(img);
    let mut margins = margins_a(img);
    let tile_areas = img.uses_tile_areas();
    // `skin-image-formats.md` §3 v1.9/v1.11: lauter gleiche Zeilen (Spalten) → das Einzelbild
    // füllt die ganze Höhe (Breite), wenn Ränder A gesetzt sind oder der Streckmodus nicht
    // Center ist; in der anderen Richtung
    // gelten sie wie sonst. Umgesetzt über ein Zwischenbild in Zielhöhe (-breite).
    // Entscheidung in `frame_rule` (N13: dieselbe wie `jam-theme res`).
    let (w, h) = (src.w as usize, src.h as usize);
    let stride = px.width as usize * 4;
    let at = |x: usize, y: usize| {
        let i = (src.y as usize + y) * stride + (src.x as usize + x) * 4;
        &px.data[i..i + 4]
    };
    let rule = frame_rule(img, px, src, (dst.w, dst.h));
    let fill_h = rule.fill == Some(FillAxis::Height);
    let fill_w = rule.fill == Some(FillAxis::Width);
    if fill_h || fill_w {
        let (tw, th) = if fill_h {
            (w, dst.h as usize)
        } else {
            (dst.w as usize, h)
        };
        let mut data = Vec::with_capacity(tw * th * 4);
        for y in 0..th {
            for x in 0..tw {
                let (sx, sy) = if fill_h { (x, 0) } else { (0, y) };
                data.extend_from_slice(at(sx, sy));
            }
        }
        if fill_h {
            margins[1] = 0;
            margins[3] = 0;
        } else {
            margins[0] = 0;
            margins[2] = 0;
        }
        let Some(view) = ImageView::new(tw as u32, th as u32, &data) else {
            return;
        };
        let src = Rect::new(0, 0, tw as i32, th as i32);
        draw_frame(s, &view, src, img, mode, margins, tile_areas, dst, clip);
        return;
    }
    draw_frame(s, &view, src, img, mode, margins, tile_areas, dst, clip);
}

/// Streckmodus des Bilds als Füllart (Vorgabe Strecken).
fn stretch_fill(img: &SkinImage) -> FillMode {
    match img.draw.map(|d| d.stretch) {
        Some(StretchMode::Tile) => FillMode::Tile,
        Some(StretchMode::Center) => FillMode::Center,
        _ => FillMode::Stretch,
    }
}

/// Ränder A (l, o, r, u).
fn margins_a(img: &SkinImage) -> [i32; 4] {
    let m = img.margins();
    [m.left, m.top, m.right, m.bottom].map(|v| v.min(i32::MAX as u32) as i32)
}

/// N13: Richtung, in der ein Einzelbild aus lauter gleichen Zeilen (Spalten) das Ziel füllt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillAxis {
    /// gleiche Zeilen → ganze Höhe
    Height,
    /// gleiche Spalten → ganze Breite
    Width,
}

/// N13: Zeichenweg eines Einzelbilds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawMethod {
    /// einfarbig mit `ifam` X = Y → Farbfläche über das ganze Ziel (§4.5 v1.5/v1.12)
    Color,
    /// Tile Areas
    TileAreas,
    /// 9-Slice nach Rändern A (Streckmodus Strecken bzw. Kacheln)
    NineSlice(FillMode),
    /// ganzes Einzelbild nach dem Streckmodus (Strecken, Kacheln, Center)
    Whole(FillMode),
}

/// N13 (Diagnose, `jam-theme res`): Entscheidung von [`draw_skin_image`] für ein Einzelbild
/// und eine Zielgröße (ohne Skalierung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawRule {
    /// Alle Pixel des Einzelbilds gleich (einfarbig).
    pub uniform: bool,
    /// Alle Zeilen des Einzelbilds gleich.
    pub rows_equal: bool,
    /// Alle Spalten des Einzelbilds gleich.
    pub cols_equal: bool,
    /// Die Regel „gleiche Zeilen/Spalten füllen“ gilt (Ränder A ≠ 0 oder nicht Center, v1.11).
    pub equal_rule: bool,
    /// Füllrichtung nach dieser Regel bei der Zielgröße.
    pub fill: Option<FillAxis>,
    /// Zeichenweg (nach dem Füllen: mit den dann geltenden Rändern).
    pub method: DrawMethod,
}

/// Zeichenregel des Einzelbilds `frame` (außerhalb: 0) von `img` für die Zielgröße `dst`
/// (B, H); `None` ohne Pixel.
pub fn draw_rule(img: &SkinImage, frame: u32, dst: (i32, i32)) -> Option<DrawRule> {
    let px = img.pixels.as_ref()?;
    let k = if frame < img.frame_count() { frame } else { 0 };
    let fr = img.frame_rect(k)?;
    let src = Rect::new(fr.x as i32, fr.y as i32, fr.width as i32, fr.height as i32);
    let uniform = uniform_color(px.width, &px.data, src).is_some();
    if colour_area(img, k, px, src).is_some() {
        return Some(DrawRule {
            uniform,
            rows_equal: true,
            cols_equal: true,
            equal_rule: false,
            fill: None,
            method: DrawMethod::Color,
        });
    }
    Some(DrawRule {
        uniform,
        ..frame_rule(img, px, src, dst)
    })
}

/// Regel für ein nicht einfarbiges Einzelbild `src` (§3 v1.9/v1.11).
fn frame_rule(
    img: &SkinImage,
    px: &jam_skin_format::image::Pixels,
    src: Rect,
    dst: (i32, i32),
) -> DrawRule {
    let mode = stretch_fill(img);
    let mut margins = margins_a(img);
    let (w, h) = (src.w.max(0) as usize, src.h.max(0) as usize);
    let stride = px.width as usize * 4;
    let at = |x: usize, y: usize| {
        let i = (src.y as usize + y) * stride + (src.x as usize + x) * 4;
        px.data.get(i..i + 4)
    };
    // BUG-130 (v1.11): nur mit Rändern A (mindestens einer ≠ 0) oder ohne Streckmodus
    // Center; Center ohne Ränder zeichnet das Einzelbild unverändert mittig
    let equal_rule = margins.iter().any(|&m| m != 0) || mode != FillMode::Center;
    let rows_equal = (1..h).all(|y| (0..w).all(|x| at(x, y) == at(x, 0)));
    let cols_equal = (1..w).all(|x| (0..h).all(|y| at(x, y) == at(0, y)));
    let fill_h = equal_rule && rows_equal && dst.1 > 0 && dst.1 as usize != h;
    let fill_w = !fill_h && equal_rule && cols_equal && dst.0 > 0 && dst.0 as usize != w;
    let fill = if fill_h {
        margins[1] = 0;
        margins[3] = 0;
        Some(FillAxis::Height)
    } else if fill_w {
        margins[0] = 0;
        margins[2] = 0;
        Some(FillAxis::Width)
    } else {
        None
    };
    // wie `draw_frame`
    let method = if img.uses_tile_areas() {
        DrawMethod::TileAreas
    } else if margins != [0; 4] && mode != FillMode::Center {
        DrawMethod::NineSlice(mode)
    } else {
        DrawMethod::Whole(mode)
    };
    DrawRule {
        uniform: false,
        rows_equal,
        cols_equal,
        equal_rule,
        fill,
        method,
    }
}

/// D3: Einzelbild `frame` der Variante `v` (Dichte `density`) nach `dst`; `false`, wenn die
/// Variante dafür nicht taugt (dann zeichnet der Aufrufer das Grundbild).
fn draw_variant(
    s: &mut Surface,
    v: &SkinImage,
    density: f32,
    frame: u32,
    dst: Rect,
    clip: &Rect,
) -> bool {
    let Some(px) = &v.pixels else {
        return false;
    };
    let Some(view) = ImageView::new(px.width, px.height, &px.data) else {
        return false;
    };
    let k = if frame < v.frame_count() { frame } else { 0 };
    let Some(fr) = v.frame_rect(k) else {
        return false;
    };
    let src = Rect::new(fr.x as i32, fr.y as i32, fr.width as i32, fr.height as i32);
    if let Some(c) = colour_area(v, k, px, src) {
        s.fill_rect(dst, Pargb(c), clip);
        return true;
    }
    let mode = match v.draw.map(|d| d.stretch) {
        Some(StretchMode::Tile) => FillMode::Tile,
        Some(StretchMode::Center) => FillMode::Center,
        _ => FillMode::Stretch,
    };
    let m = v.margins();
    let margins = [m.left, m.top, m.right, m.bottom].map(|x| x.min(i32::MAX as u32) as i32);
    if v.uses_tile_areas() {
        let l = v.layout.unwrap_or_default();
        let areas = TileAreas {
            vertical: l.tile_direction == TileDirection::Vertical,
            areas: l.tile_areas.map(|a| (a.position, a.length)),
        };
        s.draw_tile_areas_at(&view, src, density, &areas, dst, mode, clip);
    } else if margins != [0; 4] && mode != FillMode::Center {
        s.draw_nine_slice_at(&view, src, density, margins, dst, mode, clip);
    } else {
        s.draw_image_at(&view, src, density, dst, mode, clip);
    }
    true
}

/// Zeichnet `src` nach `dst`: Tile Areas, sonst 9-Slice bei Rändern A (nicht bei Streckmodus 2,
/// der mittig bleibt, §3 v1.9), sonst ganzes Einzelbild nach dem Streckmodus.
#[allow(clippy::too_many_arguments)]
fn draw_frame(
    s: &mut Surface,
    view: &ImageView<'_>,
    src: Rect,
    img: &SkinImage,
    mode: FillMode,
    margins: [i32; 4],
    tile_areas: bool,
    dst: Rect,
    clip: &Rect,
) {
    if tile_areas {
        let l = img.layout.unwrap_or_default();
        let areas = TileAreas {
            vertical: l.tile_direction == TileDirection::Vertical,
            areas: l.tile_areas.map(|a| (a.position, a.length)),
        };
        s.draw_tile_areas(view, src, &areas, dst, mode, clip);
    } else if margins != [0; 4] && mode != FillMode::Center {
        s.draw_nine_slice(view, src, margins, dst, mode, clip);
    } else {
        s.draw_image(view, src, dst, mode, clip);
    }
}

/// Farbe (BGRA, vormultipliziert), wenn alle Pixel des Ausschnitts `src` gleich sind.
fn uniform_color(width: u32, data: &[u8], src: Rect) -> Option<[u8; 4]> {
    if src.w <= 0 || src.h <= 0 {
        return None;
    }
    let stride = width as usize * 4;
    let px = |x: i32, y: i32| -> Option<[u8; 4]> {
        let i = y as usize * stride + x as usize * 4;
        data.get(i..i + 4).map(|p| [p[0], p[1], p[2], p[3]])
    };
    let first = px(src.x, src.y)?;
    for y in src.y..src.y + src.h {
        let row = y as usize * stride;
        let a = row + src.x as usize * 4;
        let b = a + src.w as usize * 4;
        if data
            .get(a..b)?
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| *p != first)
        {
            return None;
        }
    }
    Some(first)
}

fn shrink(r: Rect, m: [i32; 4]) -> Rect {
    let [l, t, rr, b] = m;
    Rect::new(
        r.x + l,
        r.y + t,
        (r.w - l - rr).max(0),
        (r.h - t - b).max(0),
    )
}

/// Schaltflächen und Umschalter (`skin-layout.md` §7.10).
fn is_button_class(class: &str) -> bool {
    class.eq_ignore_ascii_case("Button") || class.eq_ignore_ascii_case("Switch")
}

/// Einzelbild einer Schaltfläche im Ruhezustand (`skin-data-providers.md` §5,
/// `skin-layout.md` §7.10): Gruppe = `State`, darin „normal“ (0) oder „nicht verfügbar“ (3).
/// Gruppengröße: `FramesPerState`, sonst [`default_frames_per_state`].
fn button_frame(n: &Node, count: u32) -> u32 {
    let count = count.max(1);
    let per = props::value(&n.properties, "FramesPerState")
        .and_then(props::parse_int)
        .filter(|&v| v > 0)
        .map(|v| v as u32)
        .unwrap_or_else(|| default_frames_per_state(count));
    // BUG-144 (`skin-data-providers.md` §5 v0.11): `State` = k nur bei vollständiger Gruppe
    // ((k + 1) · Gruppengröße ≤ n), sonst Gruppe 0
    let state = n
        .bound_frame
        .unwrap_or(0)
        .clamp(0, i64::from(u32::MAX))
        .try_into()
        .unwrap_or(0u32);
    let state = if (u64::from(state) + 1) * u64::from(per) <= u64::from(count) {
        state
    } else {
        0
    };
    let first = state * per;
    // Gruppen mit 3 Bildern haben kein Bild „nicht verfügbar“ [UNBESTÄTIGT, Rückfrage 54];
    // fehlt es (n < 4), gilt das erste Bild der Gruppe
    // Maus darüber (1) bzw. gedrückt (2) nach `ui-behaviour.md` §2.2
    let offset = if !n.available {
        if per >= 4 && first + 3 < count {
            3
        } else {
            0
        }
    } else {
        (n.mouse as u32).min(per - 1)
    };
    (first + offset).min(count - 1)
}

/// BUG-144 (`skin-data-providers.md` §5 v0.11): Einzelbilder je Zustand ohne
/// `FramesPerState`: 3 nur, wenn n durch 3, aber nicht durch 4 teilbar ist (z. B. 6), sonst 4
/// (7 Einzelbilder: Gruppe 0–3 = normal, Maus darüber, gedrückt, nicht verfügbar).
fn default_frames_per_state(count: u32) -> u32 {
    if count.is_multiple_of(3) && !count.is_multiple_of(4) {
        3
    } else {
        4
    }
}

/// Reihenfolge von §2.2 Schritt 2: Gruppe, dann `AlignmentLevel`, dann Dokumentreihenfolge.
fn sort_for_layout(nodes: &[Node], items: &mut [usize]) {
    items.sort_by_key(|&c| {
        let bg = nodes[c].background.unwrap_or_default();
        (bg.alignment.group(), bg.level)
    });
}

/// Gezeigtes Einzelbild eines `SliderMasked` (`skin-layout.md` v0.20 §7.16): Das letzte
/// Einzelbild ist die Wertekarte und wird nie gezeichnet; Index min(⌊p · (n − 1)⌋, n − 2), bei
/// n = 1 Einzelbild 0 [UNBESTÄTIGT].
pub fn slider_masked_frame(p: f64, frames: u32) -> u32 {
    if frames <= 1 {
        return 0;
    }
    let k = (p.clamp(0.0, 1.0) * f64::from(frames - 1)).floor() as u32;
    k.min(frames - 2)
}

#[cfg(test)]
mod rating_tests {
    use super::rating_frame;

    /// `skin-layout.md` v0.23 §7.20: Einzelbilder je Stern.
    #[test]
    fn rating_frames() {
        let frames = |avail, value, hover, n| -> Vec<u32> {
            (0..5u8)
                .map(|k| rating_frame(k, avail, value, hover, n))
                .collect()
        };
        // nicht verfügbar (Ruhezustand, §7.15): Einzelbild 0
        assert_eq!(frames(false, 3, None, 4), [0; 5]);
        // Wert 2: zwei gesetzt (1), drei nicht gesetzt (2)
        assert_eq!(frames(true, 2, None, 3), [1, 1, 2, 2, 2]);
        assert_eq!(frames(true, 0, None, 3), [2; 5]);
        // Vorschau 4: mit 4 Einzelbildern Einzelbild 3, sonst 1
        assert_eq!(frames(true, 1, Some(4), 4), [3, 3, 3, 3, 2]);
        assert_eq!(frames(true, 1, Some(4), 3), [1, 1, 1, 1, 2]);
        // weniger Einzelbilder: begrenzt
        assert_eq!(frames(true, 2, None, 2), [1, 1, 1, 1, 1]);
        assert_eq!(frames(true, 2, None, 1), [0; 5]);
    }
}
