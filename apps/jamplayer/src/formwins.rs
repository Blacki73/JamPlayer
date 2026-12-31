//! Weitere Formulare des Skins als eigene Fenster (V3, `skin-forms.md` v0.1): Infobox
//! (`InfoBoxWindow`, §2), Schnellinfo (`QFI`, §3) und Tray-Steuerung (`TrayControl` bzw.
//! `TrayControlFlow`, §4). Fehlt ein Formular im Skin, sind die Einträge ausgegraut.
//!
//! - Infobox: Hauptmenü „Infobox“ (Haken) bzw. `InfoBoxWindow.Visible` an einem Knopf; erste
//!   Lage mittig auf dem Bildschirm des Hauptfensters, danach die gespeicherte. Knöpfe:
//!   `acPlayableFileShowQTE` → Dateiinfo (V2) zum laufenden Titel,
//!   `acPlayableFileCopyInfoToClipboard` → „Interpret – Titel (Album, Jahr)“,
//!   `acPlayableFileCopyFileToClipboard` → Pfad als `text/uri-list`.
//! - Schnellinfo: nach [`QFI_DELAY`] Verweilen über einem Playlist-Eintrag (nicht über
//!   Kopfzeilen) neben der Maus ([`qfi_position`]), immer im Vordergrund, ohne Fokus; schließt
//!   beim Verlassen des Eintrags bzw. der Schnellinfo (nach [`QFI_GRACE`], damit die Maus in die
//!   Schnellinfo wechseln kann), bei Klick, Mausrad und Tastendruck. Hauptmenü „Schnellinfo“
//!   (Vorgabe an). Unter Wayland ein Popup an der Maus im Elternfenster (V6, Rückfrage 217).
//! - Tray-Steuerung: Menü des Infobereichs „Steuerung zeigen“; Lage an der Maus bzw. unten
//!   rechts am Bildschirm ([`tray_position`], Rückfrage 206); bleibt sichtbar, wenn die übrigen
//!   Fenster im Infobereich sind. `TrayControl.RestoreFromTray` zeigt das Hauptfenster,
//!   `TrayControl.Pin`/`StayOnTop` sind Umschalter; schließt bei Fokusverlust, außer angeheftet.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use jam_render::window::{Anchor, AnchorSide, ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_skin_engine::{ActionHandler, Form, FormLoader, ListKey, PlaybackState, TrackData};

use super::{form_pointer, winlayout, FormWindow};

/// Formular der Infobox.
pub const INFOBOX_FORM: &str = "InfoBoxWindow";
/// Formular der Schnellinfo.
pub const QFI_FORM: &str = "QFI";
/// Formulare der Tray-Steuerung, in dieser Reihenfolge gesucht (Rückfrage 206).
pub const TRAY_FORMS: [&str; 2] = ["TrayControl", "TrayControlFlow"];

/// Fensterschlüssel der Infobox.
pub const INFOBOX_KEY: u64 = 4;
/// Fensterschlüssel der Schnellinfo.
pub const QFI_KEY: u64 = 5;
/// Fensterschlüssel der Tray-Steuerung.
pub const TRAY_KEY: u64 = 6;

/// Verweilzeit über einem Eintrag bis zur Schnellinfo.
pub const QFI_DELAY: Duration = Duration::from_secs(1);
/// Nach dem Verlassen des Eintrags bleibt die Schnellinfo so lange, damit die Maus hinein
/// wechseln kann.
pub const QFI_GRACE: Duration = Duration::from_millis(300);
/// Abstand der Schnellinfo zur Maus (rechts unterhalb, wie ein Tooltip).
pub const QFI_OFFSET: (i32, i32) = (12, 18);
/// Abstand der Tray-Steuerung zu Maus und Bildschirmrand.
pub const TRAY_MARGIN: i32 = 8;

/// Aktionen der weiteren Formulare (an [`super::ACTIONS`] angehängt).
pub const FORM_ACTIONS: &[&str] = &[
    "InfoBoxWindow.Visible",
    "acPlayableFileShowQTE",
    "acPlayableFileCopyInfoToClipboard",
    "acPlayableFileCopyFileToClipboard",
    "prvQFI.ActionEditInfo",
    "prvQFI.ActionCopyInfo",
    "prvQFI.ActionCopyFile",
    "prvQFI.ActionClose",
    "prvQFI.FileName",
    "acPlayableFileShowFileInfoAtCursor",
    "TrayControl.MinimizedToTray",
    "TrayControl.RestoreFromTray",
    "TrayControl.Pin",
    "TrayControl.StayOnTop",
    "TrayControlFlow.RestoreFromTray",
    "TrayControlFlow.Pin",
    "TrayControlFlow.StayOnTop",
];

/// Ein Formular des Skins als eigenes Fenster.
pub struct SkinPane {
    pub form: Form,
    /// Name des geladenen Formulars
    pub name: String,
    pub open: bool,
    /// Bildzähler
    pub generation: u64,
    /// Lage (Bildschirm)
    pub pos: Option<(i32, i32)>,
}

impl SkinPane {
    /// Erstes vorhandene Formular aus `names`, das das Hauptformular nicht selbst einbettet.
    pub fn load(
        loader: &mut FormLoader<'_>,
        main: &Form,
        names: &[&str],
        handler: &Arc<dyn ActionHandler>,
    ) -> Option<SkinPane> {
        names.iter().find_map(|&n| {
            if main.embeds_form(n) {
                return None;
            }
            let mut form = loader.load(n).ok()?;
            form.set_action_handler(handler.clone());
            Some(SkinPane {
                form,
                name: n.to_owned(),
                open: false,
                generation: 0,
                pos: None,
            })
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.form.initial_size()
    }

    fn render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.form.layout(size);
        let mut s = Surface::for_ui(size.0, size.1)?;
        self.form.render(&mut s);
        Some(s)
    }

    fn spec(&self, key: u64, title: String, pos: (i32, i32)) -> ExtraSpec {
        let size = self.size();
        ExtraSpec {
            key,
            title,
            size,
            pos: Some(pos),
            generation: self.generation,
            min_size: size,
            max_size: (Some(size.0), Some(size.1)),
            ..ExtraSpec::default()
        }
    }
}

/// Verweilen und Anzeige der Schnellinfo.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Hover {
    /// Eintrag unter der Maus, seit wann, Maus (Bildschirm)
    pub pending: Option<(usize, Instant, (i32, i32))>,
    /// gezeigter Eintrag und Lage der Schnellinfo
    pub shown: Option<(usize, (i32, i32))>,
    /// Schließen fällig (Maus hat Eintrag bzw. Schnellinfo verlassen)
    pub close_at: Option<Instant>,
    /// Kein neues Verweilen über diesem Eintrag (nach Klick, Mausrad, Taste)
    pub blocked: Option<usize>,
    /// Fenster des Verweilens (`None` = Hauptfenster) und Maus darin, wie bei `pending`
    /// (Elternfenster der Schnellinfo unter Wayland, V6)
    pub from: (Option<u64>, (i32, i32)),
    /// `from` beim Zeigen (bleibt, solange die Schnellinfo offen ist)
    pub shown_from: (Option<u64>, (i32, i32)),
    /// R1: letzte Maus über dem Hauptfenster bzw. der abgelösten Playlist (wie `from`),
    /// auch außerhalb der Einträge
    pub last_mouse: (Option<u64>, (i32, i32)),
    /// R1: die Schnellinfo zeigt die laufende Datei (`acPlayableFileShowFileInfoAtCursor`),
    /// nicht den Eintrag `shown`
    pub playing: bool,
}

/// Zustand der weiteren Formulare.
pub struct Panes {
    pub infobox: Option<SkinPane>,
    pub qfi: Option<SkinPane>,
    pub tray: Option<SkinPane>,
    /// Schnellinfo eingeschaltet (Hauptmenü, Vorgabe an)
    pub qfi_enabled: bool,
    pub hover: Hover,
    /// `TrayControl.Pin`: nicht bei Fokusverlust schließen
    pub tray_pin: bool,
    /// `TrayControl.StayOnTop`
    pub tray_on_top: bool,
    /// Tray-Steuerung wartet auf ihre Lage (Maus)
    pub tray_request: bool,
    /// Tray-Steuerung hat den Fokus
    pub tray_focused: bool,
    /// Liedtext des laufenden Titels (Pfad, Text mit Zeitmarken und Herkunft; X5)
    pub lyrics: Option<(PathBuf, jam_tags::lyrics::Lyrics)>,
    /// Aktuelle Zeile des synchronen Liedtexts (X5)
    pub lyrics_line: Option<usize>,
    /// Mitscrollen des Liedtexts in der Infobox (X5)
    pub lyrics_follow: crate::lyricsync::Follow,
    /// Bildschirm und Ursprung des Hauptfensters (letzte Umgebung)
    pub screen: (i32, i32, u32, u32),
    pub origin: (i32, i32),
    /// Kopiertes (Inhaltsart, Text), zuletzt zuerst; nur für Tests ausgewertet
    pub copied: Vec<(String, String)>,
    /// Desktop-Zwischenablage benutzen (Tests: aus)
    pub desktop_clipboard: bool,
    /// Musikbibliothek (W2): Formular und Zustand
    pub library: Option<SkinPane>,
    pub ml: super::mlwin::MlState,
    /// BUG-115: eigene Fenster des Skins (Formulare mit `master`, [`super::skinforms`])
    pub custom: Vec<SkinPane>,
    /// BUG-122: `master` je eigenem Fenster (gleiche Reihenfolge wie `custom`)
    pub custom_masters: Vec<String>,
}

impl Panes {
    pub fn load(
        loader: &mut FormLoader<'_>,
        main: &Form,
        handler: Arc<dyn ActionHandler>,
    ) -> Panes {
        // R2c (BUG-055, Rückfrage 498): die Schnellinfo zeigt immer den überfahrenen Eintrag,
        // auch wo der Skin sie an die Wiedergabe bindet
        let mut qfi = SkinPane::load(loader, main, &[QFI_FORM], &handler);
        if let Some(p) = qfi.as_mut() {
            p.form.rebind_source("prvPlayingFileInfo", "prvQFI");
        }
        // BUG-115: übrige Formulare mit `master` als eigene Fenster des Skins (nicht
        // eingebettete). BUG-122 (v0.10): die festen Formulare (`skin-forms.md` §1) nie, auch
        // `DropWheel` nicht (erscheint nur beim Ziehen, noch nicht umgesetzt)
        let known = [
            INFOBOX_FORM,
            QFI_FORM,
            TRAY_FORMS[0],
            TRAY_FORMS[1],
            super::mlwin::ML_FORM,
            super::eqwin::EQ_FORM,
            "PlaylistFrame",
            super::MAIN_FORM,
            super::skinforms::DROP_WHEEL_FORM,
        ];
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        let main_stem = stem(main.name());
        let mut custom = Vec::new();
        let mut custom_masters = Vec::new();
        for (n, master) in jam_skin_engine::skin_window_forms(loader.skin()) {
            if known.iter().any(|k| stem(k) == stem(&n)) || stem(&n) == main_stem {
                continue;
            }
            let Some(mut p) = SkinPane::load(loader, main, &[n.as_str()], &handler) else {
                continue;
            };
            // BUG-116/124: ScrollView-Inhalt nur hier ohne Einfluss auf die Größe
            p.form.set_scroll_content_free(true);
            // BUG-116: ohne gemerkten Stand nach `InitialVisible` (fehlt = sichtbar); BUG-122:
            // nur mit dem Hauptfenster als Master beim Start
            p.open = super::skinforms::initially_visible(&p)
                && super::skinforms::is_main_master(&master, main.name());
            custom.push(p);
            custom_masters.push(master);
        }
        Panes {
            infobox: SkinPane::load(loader, main, &[INFOBOX_FORM], &handler),
            qfi,
            tray: SkinPane::load(loader, main, &TRAY_FORMS, &handler),
            library: SkinPane::load(loader, main, &[super::mlwin::ML_FORM], &handler),
            custom,
            custom_masters,
            ..Panes::empty()
        }
    }

    /// Ohne Formulare (Platzhalter).
    pub fn empty() -> Panes {
        Panes {
            infobox: None,
            qfi: None,
            tray: None,
            qfi_enabled: true,
            hover: Hover::default(),
            tray_pin: false,
            tray_on_top: false,
            tray_request: false,
            tray_focused: false,
            lyrics: None,
            lyrics_line: None,
            lyrics_follow: Default::default(),
            screen: (0, 0, 1024, 768),
            origin: (0, 0),
            copied: Vec::new(),
            desktop_clipboard: true,
            library: None,
            ml: Default::default(),
            custom: Vec::new(),
            custom_masters: Vec::new(),
        }
    }

    /// Gespeicherte Einstellungen und Lagen übernehmen (V3).
    pub fn restore(&mut self, l: &jam_session::state::WindowLayout) {
        if let (Some(g), Some(p)) = (l.infobox, self.infobox.as_mut()) {
            p.pos = Some((g.x, g.y));
        }
        if let Some(p) = self.infobox.as_mut() {
            p.open = l.infobox_open;
        }
        if let Some(p) = self.library.as_mut() {
            p.pos = l.library.map(|g| (g.x, g.y));
            p.open = l.library_open;
        }
        self.ml.size = l.library.map(|g| (g.w.max(1), g.h.max(1)));
        self.ml.split = l.library_split;
        if let Some(g) = l.library_grouping {
            self.ml.set_grouping(g);
        }
        // N6: Sortierung und Filter je Ansicht
        self.ml.columns = l
            .library_columns
            .iter()
            .filter_map(|(k, c)| {
                let (s, g) = k.split_once(':')?;
                let st = super::mlwin::ColumnState {
                    sort: c.sort.filter(|s| s.0 < jam_skin_engine::ML_COLUMNS.len()),
                    hidden: c
                        .hidden
                        .iter()
                        .map(|(c, v)| (*c, v.iter().cloned().collect()))
                        .collect(),
                    // W-7: Text- und Bereichsfilter (nur für Spalten dieser Art)
                    text: c
                        .text
                        .iter()
                        .filter(|(c, f)| {
                            super::mlwin::filter_kind(**c) == super::mlwin::FilterKind::Text
                                && !f.is_empty()
                        })
                        .map(|(c, f)| (*c, f.clone()))
                        .collect(),
                    ranges: c
                        .ranges
                        .iter()
                        .filter(|(c, f)| {
                            matches!(
                                super::mlwin::filter_kind(**c),
                                super::mlwin::FilterKind::Year | super::mlwin::FilterKind::Date
                            ) && !f.is_empty()
                        })
                        .map(|(c, f)| (*c, *f))
                        .collect(),
                };
                Some(((s.parse().ok()?, g.parse().ok()?), st))
            })
            .collect();
        // BUG-090: Spaltenbreiten je Ansicht
        self.ml.widths = l
            .library_columns
            .iter()
            .filter(|(_, c)| !c.widths.is_empty())
            .filter_map(|(k, c)| {
                let (s, g) = k.split_once(':')?;
                let w = c
                    .widths
                    .iter()
                    .filter(|(c, _)| **c < jam_skin_engine::ML_COLUMNS.len())
                    .map(|(c, w)| (*c, (*w).max(jam_skin_engine::ML_COLUMN_MIN_WIDTH)))
                    .collect();
                Some(((s.parse().ok()?, g.parse().ok()?), w))
            })
            .collect();
        self.qfi_enabled = !l.quick_info_off;
        self.tray_pin = l.tray_pinned;
        self.tray_on_top = l.tray_on_top;
    }

    /// Zustand zum Speichern (V3).
    pub fn save(&self, l: &mut jam_session::state::WindowLayout) {
        if let Some(p) = self.infobox.as_ref() {
            let (w, h) = p.size();
            l.infobox = p
                .pos
                .map(|(x, y)| jam_session::state::WindowGeom { x, y, w, h });
            l.infobox_open = p.open;
        }
        if let Some(p) = self.library.as_ref() {
            let (w, h) = self.ml.size.unwrap_or_else(|| p.size());
            l.library = p
                .pos
                .map(|(x, y)| jam_session::state::WindowGeom { x, y, w, h });
            l.library_open = p.open;
        }
        l.library_split = self.ml.split;
        l.library_grouping = (self.ml.grouping != 0).then_some(self.ml.grouping);
        l.library_columns = self
            .ml
            .columns
            .iter()
            .filter(|(_, c)| c.sort.is_some() || c.any_filter())
            .map(|((s, g), c)| {
                (
                    format!("{s}:{g}"),
                    jam_session::state::LibraryColumns {
                        sort: c.sort,
                        hidden: c
                            .hidden
                            .iter()
                            .map(|(c, v)| (*c, v.iter().cloned().collect()))
                            .collect(),
                        widths: Default::default(),
                        text: c.text.clone(),
                        ranges: c.ranges.clone(),
                    },
                )
            })
            .collect();
        // BUG-090: Spaltenbreiten je Ansicht dazu
        for ((s, g), w) in self.ml.widths.iter().filter(|(_, w)| !w.is_empty()) {
            l.library_columns
                .entry(format!("{s}:{g}"))
                .or_default()
                .widths = w.clone();
        }
        l.quick_info_off = !self.qfi_enabled;
        l.tray_pinned = self.tray_pin;
        l.tray_on_top = self.tray_on_top;
    }

    /// Zustand (offen, Lagen, Einstellungen) aus `old` übernehmen (Skinwechsel).
    pub fn take_over(&mut self, old: Panes) {
        let keep = |new: &mut Option<SkinPane>, old: Option<SkinPane>| {
            if let (Some(n), Some(o)) = (new.as_mut(), old) {
                n.open = o.open;
                n.pos = o.pos;
                n.generation = o.generation + 1;
            }
        };
        keep(&mut self.infobox, old.infobox);
        keep(&mut self.tray, old.tray);
        keep(&mut self.library, old.library);
        // BUG-115: eigene Fenster stellt `restore_skin_windows` je Skin her
        self.ml = old.ml;
        self.ml.invalidate();
        self.qfi_enabled = old.qfi_enabled;
        self.tray_pin = old.tray_pin;
        self.tray_on_top = old.tray_on_top;
        self.lyrics = old.lyrics;
        self.screen = old.screen;
        self.origin = old.origin;
        self.desktop_clipboard = old.desktop_clipboard;
    }

    pub(super) fn forms_mut(&mut self) -> impl Iterator<Item = &mut SkinPane> {
        self.infobox
            .iter_mut()
            .chain(self.qfi.iter_mut())
            .chain(self.tray.iter_mut())
            .chain(self.library.iter_mut())
            .chain(self.custom.iter_mut())
    }
}

/// Textzeile für „Info kopieren“: „Interpret – Titel (Album, Jahr)“; fehlende Teile entfallen,
/// ohne Titel der Dateiname (Rückfrage 203).
pub fn copy_info_text(t: &TrackData) -> String {
    fn nonempty(s: &Option<String>) -> Option<&str> {
        s.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
    let title = nonempty(&t.title).map(str::to_owned).unwrap_or_else(|| {
        t.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let mut s = match nonempty(&t.artist) {
        Some(a) => format!("{a} – {title}"),
        None => title,
    };
    let year = nonempty(&t.date).map(|d| d.chars().take(4).collect::<String>());
    let extra: Vec<String> = [nonempty(&t.album).map(str::to_owned), year]
        .into_iter()
        .flatten()
        .collect();
    if !extra.is_empty() {
        s.push_str(&format!(" ({})", extra.join(", ")));
    }
    s
}

/// Linke obere Ecke eines Fensters der Größe `size` mittig auf `screen` (§2).
pub fn centered(screen: (i32, i32, u32, u32), size: (u32, u32)) -> (i32, i32) {
    let (x, y, w, h) = screen;
    (
        x + (w as i32 - size.0 as i32) / 2,
        y + (h as i32 - size.1 as i32) / 2,
    )
}

/// `v` so, dass [v, v + len) in [lo, lo + span) liegt (bei zu großem Fenster am Anfang).
pub fn clamp_into(v: i32, len: u32, lo: i32, span: u32) -> i32 {
    let hi = lo + span as i32 - len as i32;
    v.min(hi).max(lo)
}

/// Lage der Schnellinfo zur Maus `mouse` (Bildschirm): rechts unterhalb um [`QFI_OFFSET`];
/// reicht der Platz nicht, links bzw. oberhalb der Maus; immer innerhalb des Bildschirms.
pub fn qfi_position(
    mouse: (i32, i32),
    size: (u32, u32),
    screen: (i32, i32, u32, u32),
) -> (i32, i32) {
    let (sx, sy, sw, sh) = screen;
    let (w, h) = (size.0 as i32, size.1 as i32);
    let mut x = mouse.0 + QFI_OFFSET.0;
    if x + w > sx + sw as i32 {
        x = mouse.0 - QFI_OFFSET.0 - w;
    }
    let mut y = mouse.1 + QFI_OFFSET.1;
    if y + h > sy + sh as i32 {
        y = mouse.1 - QFI_OFFSET.0 - h;
    }
    (clamp_into(x, size.0, sx, sw), clamp_into(y, size.1, sy, sh))
}

/// Lage der Tray-Steuerung (Rückfrage 206): mit bekannter Maus waagerecht mittig an ihr, über
/// ihr in der unteren Bildschirmhälfte, sonst unter ihr; ohne Maus unten rechts. Abstand
/// [`TRAY_MARGIN`], immer innerhalb des Bildschirms.
pub fn tray_position(
    pointer: Option<(i32, i32)>,
    size: (u32, u32),
    screen: (i32, i32, u32, u32),
) -> (i32, i32) {
    let (sx, sy, sw, sh) = screen;
    let (w, h) = (size.0 as i32, size.1 as i32);
    let (x, y) = match pointer {
        Some((px, py)) => {
            let below = py < sy + sh as i32 / 2;
            (
                px - w / 2,
                if below {
                    py + TRAY_MARGIN
                } else {
                    py - TRAY_MARGIN - h
                },
            )
        }
        None => (
            sx + sw as i32 - w - TRAY_MARGIN,
            sy + sh as i32 - h - TRAY_MARGIN,
        ),
    };
    (clamp_into(x, size.0, sx, sw), clamp_into(y, size.1, sy, sh))
}

impl FormWindow {
    /// Hat der Skin eine Infobox?
    pub fn has_infobox(&self) -> bool {
        self.forms.infobox.is_some()
    }

    /// Ist die Infobox offen?
    pub fn infobox_open(&self) -> bool {
        self.forms.infobox.as_ref().is_some_and(|p| p.open)
    }

    /// Infobox öffnen/schließen; `true` bei Änderung.
    pub fn set_infobox_open(&mut self, open: bool) -> bool {
        let Some(p) = self.forms.infobox.as_mut() else {
            return false;
        };
        if p.open == open {
            return false;
        }
        p.open = open;
        p.generation += 1;
        self.update();
        true
    }

    /// Schnellinfo möglich: Formular vorhanden (unter Wayland als Popup, V6).
    pub fn has_quick_info(&self) -> bool {
        self.forms.qfi.is_some()
    }

    /// Schnellinfo eingeschaltet (Hauptmenü)?
    pub fn quick_info_enabled(&self) -> bool {
        self.forms.qfi_enabled
    }

    /// Schnellinfo ein/aus; aus schließt eine offene.
    pub fn set_quick_info(&mut self, on: bool) {
        self.forms.qfi_enabled = on;
        if !on {
            self.qfi_close(None);
        }
    }

    /// Hat der Skin eine Tray-Steuerung?
    pub fn has_tray_control(&self) -> bool {
        self.forms.tray.is_some()
    }

    /// Ist die Tray-Steuerung offen? (Tests; BUG-122: Master eigener Fenster)
    pub fn tray_control_open(&self) -> bool {
        self.forms.tray.as_ref().is_some_and(|p| p.open)
    }

    /// Tray-Steuerung zeigen (Menü des Infobereichs); Lage beim nächsten Abgleich.
    pub fn show_tray_control(&mut self) -> bool {
        let Some(p) = self.forms.tray.as_mut() else {
            return false;
        };
        if p.open {
            return false;
        }
        p.open = true;
        p.generation += 1;
        self.forms.tray_request = true;
        self.forms.tray_focused = false;
        self.update();
        true
    }

    /// Tray-Steuerung schließen; `true` bei Änderung.
    pub fn close_tray_control(&mut self) -> bool {
        let Some(p) = self.forms.tray.as_mut().filter(|p| p.open) else {
            return false;
        };
        p.open = false;
        self.forms.tray_request = false;
        self.update();
        true
    }

    /// Formular der Schnellinfo bzw. der anderen Fenster (für Tests).
    #[cfg(test)]
    pub fn pane_form(&self, key: u64) -> Option<&Form> {
        match key {
            INFOBOX_KEY => self.forms.infobox.as_ref(),
            QFI_KEY => self.forms.qfi.as_ref(),
            TRAY_KEY => self.forms.tray.as_ref(),
            super::mlwin::ML_KEY => self.forms.library.as_ref(),
            k => super::skinforms::index_of(k).and_then(|k| self.forms.custom.get(k)),
        }
        .map(|p| &p.form)
    }

    /// Weitere Formulare im Wiedergabezustand: offene Fenster, Liedtext, Eintrag der
    /// Schnellinfo, Umschalter der Tray-Steuerung.
    pub(super) fn forms_apply(&mut self, st: &mut PlaybackState) {
        // Musikbibliothek (W2): Inhalt nur bei offenem Fenster
        st.library = self.ml_view();
        // Umschalter der Titelleiste bzw. des Bibliotheksknopfs (F6a, BUG-036/037)
        st.on_top = self.on_top;
        // BUG-112: Nachtmodus aus dem Portal (ohne Desktop 0)
        st.night_mode = self.desktop.as_ref().is_some_and(|d| d.appearance.dark());
        st.library_window = self.library_open();
        // S2 (BUG-062): abgedockte, ausgeblendete Playlist → `PlaylistFrame.Visible` = 0
        if let Some(p) = self.pl.as_ref().filter(|p| p.open && p.hidden) {
            st.closed_forms.push(p.name.clone());
        }
        let f = &mut self.forms;
        for p in [&f.infobox, &f.qfi, &f.tray, &f.library]
            .into_iter()
            .flatten()
        {
            let shown = if p.name == QFI_FORM {
                f.hover.shown.is_some()
            } else {
                p.open
            };
            if shown {
                st.open_forms.push(p.name.clone());
            }
        }
        // BUG-115: eigene Fenster – `.Visible`/`.Active` nach Sichtbarkeit (BUG-122: nur mit
        // sichtbarem Master)
        let shown: Vec<bool> = (0..self.forms.custom.len())
            .map(|k| self.skin_window_shown(k))
            .collect();
        let f = &mut self.forms;
        for (p, shown) in f.custom.iter().zip(shown) {
            if shown {
                st.open_forms.push(p.name.clone());
            } else {
                st.closed_forms.push(p.name.clone());
            }
        }
        if f.tray.as_ref().is_some_and(|p| p.open) {
            st.tray_pin = f.tray_pin;
            st.tray_on_top = f.tray_on_top;
        }
        st.qfi = if f.hover.playing && f.hover.shown.is_some() {
            st.track.clone()
        } else {
            f.hover.shown.and_then(|(k, _)| st.playlist.get(k).cloned())
        };
        // Cover der Schnellinfo (W3): nur das des Eintrags – Datei, Podcast-Folge bzw. Podcast,
        // Senderlogo –, nie das laufende (R2c, BUG-055)
        st.qfi_cover = st.qfi.as_ref().and_then(|t| self.entry_cover(t));
        let f = &mut self.forms;
        // Liedtext (nur mit Infobox im Skin; je Titel einmal gelesen): SYLT, Tag, `.lrc`
        // (X5); LRC-Zeitmarken ausgeblendet (W5, Antwort 230)
        let mut line = None;
        if f.infobox.is_some() {
            if let Some(t) = &st.track {
                if f.lyrics.as_ref().is_none_or(|(p, _)| *p != t.path) {
                    let tag = jam_tags::fileinfo::read(&t.path)
                        .map(|i| i.tags.lyrics)
                        .unwrap_or_default();
                    f.lyrics = Some((t.path.clone(), jam_tags::lyrics::load(&t.path, &tag)));
                    f.lyrics_follow.reset();
                }
                if let Some((_, l)) = &f.lyrics {
                    st.lyrics = Some(l.synced.text.clone());
                    // Zeitbezug: Wiedergabeposition der Engine (Spulen wirkt sofort)
                    line = l.synced.current_line(st.position_ms);
                }
            }
        }
        f.lyrics_line = line;
        let now = Instant::now();
        self.lyrics_sync(now);
        // Dateiinfo, Karte „Liedtext“ (X5)
        if let Some(p) = self.info.as_mut() {
            let color = self.form.playlist_playing_color();
            let playing = st.track.as_ref().map(|t| t.path.as_path());
            p.set_play_position(playing, st.position_ms, color, now);
        }
    }

    /// Liedtext-Element der Infobox (an `prvPlayingFileInfo.LiveLyrics` gebunden, in einer
    /// Ansicht).
    fn infobox_lyrics_node(&self) -> Option<usize> {
        let f = &self.forms.infobox.as_ref()?.form;
        f.nodes_bound_to("prvPlayingFileInfo", "LiveLyrics")
            .into_iter()
            .find(|&i| f.text_line_in_view(i, 0).is_some())
    }

    /// Synchroner Liedtext der Infobox (X5): aktuelle Zeile hervorheben (Farbe des laufenden
    /// Playlist-Eintrags im Skin, sonst fett; Rückfrage 259) und mitscrollen (Rückfrage 260).
    /// `true` bei Änderung.
    pub(super) fn lyrics_sync(&mut self, now: Instant) -> bool {
        let Some(node) = self.infobox_lyrics_node() else {
            return false;
        };
        let color = self.form.playlist_playing_color();
        let line = self.forms.lyrics_line;
        let Some(p) = self.forms.infobox.as_mut() else {
            return false;
        };
        let mark = line.map(|line| jam_skin_engine::LineMark { line, color });
        let mut changed = p.form.set_line_mark(node, mark);
        if p.open {
            let target = line.and_then(|l| {
                let (view, top, lh) = p.form.text_line_in_view(node, l)?;
                let h = p.form.nodes()[view].rect.h;
                let max = p.form.scroll_view_max(view);
                Some((view, crate::lyricsync::target(top, lh, h, max)))
            });
            let view = target
                .map(|t| t.0)
                .or_else(|| p.form.text_line_in_view(node, 0).map(|t| t.0));
            if let Some(view) = view {
                let cur = p.form.scroll_view_offset(view);
                if let Some(to) = self.forms.lyrics_follow.tick(now, cur, target.map(|t| t.1)) {
                    changed |= p.form.set_scroll_view_offset(view, to);
                }
            }
        }
        if changed {
            p.generation += 1;
        }
        changed
    }

    /// Bildlauf des Liedtexts der Infobox (X5: eigenes Blättern erkennen).
    fn lyrics_offset(&self) -> Option<i32> {
        let node = self.infobox_lyrics_node()?;
        let f = &self.forms.infobox.as_ref()?.form;
        let (view, _, _) = f.text_line_in_view(node, 0)?;
        Some(f.scroll_view_offset(view))
    }

    /// Klick auf eine Liedtextzeile der Infobox (X5, Rückfrage 261): Sprung zu ihrer Zeit.
    /// `true`, wenn gesprungen wurde.
    fn lyrics_click(&mut self, x: i32, y: i32) -> bool {
        let Some(node) = self.infobox_lyrics_node() else {
            return false;
        };
        let Some(p) = self.forms.infobox.as_ref() else {
            return false;
        };
        let Some((_, line)) = p.form.text_line_at(x, y).filter(|&(n, _)| n == node) else {
            return false;
        };
        let Some(ms) = self
            .forms
            .lyrics
            .as_ref()
            .and_then(|(_, l)| l.synced.line_time(line))
        else {
            return false;
        };
        let Some(s) = self.live.as_mut().map(|l| &mut l.session) else {
            return false;
        };
        if s.state() == jam_core::PlayerState::Stopped {
            return false;
        }
        s.seek(Duration::from_millis(ms));
        self.forms.lyrics_follow.reset();
        true
    }

    /// Neue Werte an die Formulare der weiteren Fenster.
    /// Neuen Zustand an die weiteren Formulare geben. `library_dirty = false`: Das
    /// Bibliotheksfenster bleibt ungezeichnet (F6b, BUG-042: es zeigt die Position nicht
    /// feiner als in Sekunden, wurde aber bei jeder Änderung neu gezeichnet).
    pub(super) fn forms_set_pins(
        &mut self,
        pins: &Arc<jam_skin_engine::RestState>,
        library_dirty: bool,
    ) {
        let lib = self.forms.library.as_ref().map(|p| p as *const SkinPane);
        for p in self.forms.forms_mut() {
            p.form.set_pin_source(pins.clone());
            if library_dirty || lib != Some(p as *const SkinPane) {
                p.generation += 1;
            }
        }
    }

    /// Fensterliste der weiteren Formulare.
    pub(super) fn forms_specs(&mut self, env: &PopupEnv) -> Vec<ExtraSpec> {
        self.forms.screen = env.screen;
        self.forms.origin = env.origin;
        let mut v = Vec::new();
        let screen = env.screen;
        if let Some(p) = self.forms.infobox.as_ref().filter(|p| p.open) {
            let pos = p.pos.unwrap_or_else(|| centered(screen, p.size()));
            v.push(p.spec(
                INFOBOX_KEY,
                format!("{} – {}", crate::i18n::tr("title.infobox"), self.title),
                pos,
            ));
        }
        if let (Some(p), Some((_, pos))) = (self.forms.qfi.as_ref(), self.forms.hover.shown) {
            let (parent, mouse) = self.forms.hover.shown_from;
            let (ox, oy) = QFI_OFFSET;
            v.push(ExtraSpec {
                on_top: true,
                passive: true,
                // rechts unterhalb der Maus um QFI_OFFSET, am Rand links bzw. oberhalb
                anchor: Some(Anchor {
                    parent,
                    rect: (mouse.0 - ox, mouse.1 - oy, 2 * ox as u32, 2 * oy as u32),
                    side: AnchorSide::BelowRight,
                }),
                ..p.spec(
                    QFI_KEY,
                    format!("{} – {}", crate::i18n::tr("title.quick_info"), self.title),
                    pos,
                )
            });
        }
        if self.forms.tray_request {
            if let Some(p) = self.forms.tray.as_mut().filter(|p| p.open) {
                p.pos = Some(tray_position(env.pointer, p.size(), screen));
                self.forms.tray_request = false;
            }
        }
        if let Some(p) = self.forms.tray.as_ref().filter(|p| p.open) {
            let pos = p
                .pos
                .unwrap_or_else(|| tray_position(None, p.size(), screen));
            v.push(ExtraSpec {
                on_top: self.forms.tray_on_top,
                standalone: true,
                ..p.spec(
                    TRAY_KEY,
                    format!("{} – {}", crate::i18n::tr("title.tray_control"), self.title),
                    pos,
                )
            });
        }
        // BUG-115: eigene Fenster des Skins; erste Lage mittig über dem Hauptfenster, im
        // Bildschirm (BUG-116), unter Wayland mit dem Hauptfenster als Elternfenster
        for k in 0..self.forms.custom.len() {
            // BUG-122: nur solange der Master sichtbar ist
            if !self.skin_window_shown(k) {
                continue;
            }
            if self.forms.custom[k].pos.is_none() {
                let first = self.skin_window_first_pos(self.forms.custom[k].size());
                self.forms.custom[k].pos = Some(first);
            }
            let p = &self.forms.custom[k];
            v.push(ExtraSpec {
                transient: true,
                ..p.spec(
                    super::skinforms::key_of(k),
                    format!("{} – {}", super::skinforms::display_name(p), self.title),
                    p.pos.unwrap_or_default(),
                )
            });
        }
        v
    }

    fn pane_mut(&mut self, key: u64) -> Option<&mut SkinPane> {
        match key {
            INFOBOX_KEY => self.forms.infobox.as_mut(),
            QFI_KEY => self.forms.qfi.as_mut(),
            TRAY_KEY => self.forms.tray.as_mut(),
            super::mlwin::ML_KEY => self.forms.library.as_mut(),
            k => super::skinforms::index_of(k).and_then(|k| self.forms.custom.get_mut(k)),
        }
    }

    /// Bild eines weiteren Formulars.
    pub(super) fn forms_render(&mut self, key: u64, size: (u32, u32)) -> Option<Surface> {
        self.pane_mut(key)?.render(size)
    }

    /// Mausereignis in einem weiteren Formular.
    pub(super) fn forms_pointer(&mut self, key: u64, event: PointerEvent) -> Reaction {
        if self.menu.is_some() {
            if matches!(
                event,
                PointerEvent::Pressed(..) | PointerEvent::DoubleClicked(..)
            ) {
                self.menu = None;
            }
            return Reaction::default();
        }
        if key == QFI_KEY {
            match event {
                PointerEvent::Moved(..) => self.forms.hover.close_at = None,
                PointerEvent::Left => {
                    self.forms.hover.close_at = Some(Instant::now());
                }
                _ => {}
            }
        }
        let before = (key == INFOBOX_KEY).then(|| self.lyrics_offset()).flatten();
        let Some(p) = self.pane_mut(key) else {
            return Reaction::default();
        };
        let resp = form_pointer(&mut p.form, event);
        if resp.redraw {
            p.generation += 1;
        }
        // Klick auf eine Liedtextzeile (X5)
        let seeked = match event {
            PointerEvent::Pressed(x, y, jam_render::window::PointerButton::Left)
                if key == INFOBOX_KEY && !resp.acted =>
            {
                self.lyrics_click(x, y)
            }
            _ => false,
        };
        // eigenes Blättern (Rad, Leiste) hält das Mitscrollen an (X5)
        if before.is_some() && self.lyrics_offset() != before {
            self.forms.lyrics_follow.user_scrolled(Instant::now());
        }
        let Some(p) = self.pane_mut(key) else {
            return Reaction::default();
        };
        let errors = p.form.take_script_errors();
        // BUG-115: Menüs eigener Fenster des Skins (`CustomContextMenu` …)
        if let (Some(req), Some(_)) = (resp.menu, super::skinforms::index_of(key)) {
            self.menu_request = Some((req, Some(key)));
        }
        let mut r = Reaction {
            // die Schnellinfo bleibt, wo sie ist
            start_drag: resp.window_drag_started && key != QFI_KEY,
            move_by: resp.move_window.filter(|_| key != QFI_KEY),
            ..Reaction::default()
        };
        if resp.acted {
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        if seeked {
            r.redraw |= self.update();
        }
        // Klick in die Schnellinfo schließt sie (nach dem Knopf)
        if key == QFI_KEY && matches!(event, PointerEvent::Released(..)) {
            r.redraw |= self.qfi_close(None);
        }
        for e in errors {
            eprintln!("Skriptfehler: {e}");
        }
        r
    }

    /// Nimmt das Formular `key` Tasten an? Ja, solange ein Textbereich (`LayoutScrollView`)
    /// darin den Fokus hat (W4: nach Klick hinein).
    pub(super) fn forms_wants_keys(&self, key: u64) -> bool {
        key == INFOBOX_KEY
            && self
                .forms
                .infobox
                .as_ref()
                .is_some_and(|p| p.form.has_scroll_focus())
    }

    /// Taste im Formular `key` (W4): ↑/↓, Bild ↑/↓, Pos1/Ende blättern den Textbereich mit
    /// Fokus. `None`, wenn die Taste dort nicht wirkt.
    pub(super) fn forms_key(&mut self, key: u64, k: Option<Key>) -> Option<Reaction> {
        let lk = match k? {
            Key::Up => ListKey::Up,
            Key::Down => ListKey::Down,
            Key::PageUp => ListKey::PageUp,
            Key::PageDown => ListKey::PageDown,
            Key::Home => ListKey::Home,
            Key::End => ListKey::End,
            _ => return None,
        };
        let before = self.lyrics_offset();
        let p = self.pane_mut(key)?;
        if !p.form.has_scroll_focus() {
            return None;
        }
        if p.form.key_down(lk).redraw {
            p.generation += 1;
        }
        if key == INFOBOX_KEY && self.lyrics_offset() != before {
            self.forms.lyrics_follow.user_scrolled(Instant::now());
        }
        Some(Reaction::default())
    }

    /// Fensterverwaltung schließt ein weiteres Formular.
    pub(super) fn forms_closed(&mut self, key: u64) -> Reaction {
        let redraw = match key {
            INFOBOX_KEY => self.set_infobox_open(false),
            QFI_KEY => self.qfi_close(None),
            TRAY_KEY => self.close_tray_control(),
            k => super::skinforms::index_of(k).is_some_and(|k| self.set_skin_window_open(k, false)),
        };
        Reaction {
            redraw,
            ..Reaction::default()
        }
    }

    /// Lage eines weiteren Formulars merken (Schnellinfo nicht).
    pub(super) fn forms_moved(&mut self, key: u64, pos: (i32, i32)) {
        if key != QFI_KEY {
            if let Some(p) = self.pane_mut(key) {
                p.pos = Some(pos);
            }
        }
    }

    /// Fokus eines weiteren Formulars: die Tray-Steuerung schließt bei Verlust, außer angeheftet.
    pub(super) fn forms_focus(&mut self, key: u64, focused: bool) -> Reaction {
        // Fokusverlust: der Liedtext nimmt keine Tasten mehr (W4)
        if !focused {
            if let Some(p) = self.pane_mut(key) {
                p.form.clear_scroll_focus();
            }
        }
        if key != TRAY_KEY {
            return Reaction::default();
        }
        // nur ein Verlust nach erhaltenem Fokus zählt (ohne Fensterverwaltung bekommt ein neues
        // Fenster ihn womöglich nie)
        let had = std::mem::replace(&mut self.forms.tray_focused, focused);
        let redraw = had && !focused && !self.forms.tray_pin && self.close_tray_control();
        Reaction {
            redraw,
            ..Reaction::default()
        }
    }

    /// Aufträge der weiteren Formulare; `false`, wenn `a` keiner davon ist.
    pub(super) fn forms_command(&mut self, a: &str, r: &mut Reaction) -> bool {
        let a = a.replace("TrayControlFlow.", "TrayControl.");
        match a.as_str() {
            "InfoBoxWindow.Visible" => {
                let open = !self.infobox_open();
                r.redraw |= self.set_infobox_open(open);
            }
            "acPlayableFileShowQTE" | "prvQFI.ActionEditInfo" => {
                let t = if a.starts_with("prvQFI") {
                    self.qfi_track()
                } else {
                    self.state.track.clone()
                };
                if a.starts_with("prvQFI") {
                    self.qfi_close(None);
                }
                if let Some(t) = t {
                    let rr = self.open_info_paths(vec![t.path], 0);
                    r.redraw |= rr.redraw;
                }
            }
            "acPlayableFileCopyInfoToClipboard" | "prvQFI.ActionCopyInfo" => {
                let t = if a.starts_with("prvQFI") {
                    self.qfi_track()
                } else {
                    self.state.track.clone()
                };
                if let Some(t) = t {
                    self.copy_text(&copy_info_text(&t));
                }
            }
            "acPlayableFileCopyFileToClipboard" | "prvQFI.ActionCopyFile" => {
                let t = if a.starts_with("prvQFI") {
                    self.qfi_track()
                } else {
                    self.state.track.clone()
                };
                if let Some(t) = t {
                    self.copy_file(&t.path);
                }
            }
            "prvQFI.ActionClose" => r.redraw |= self.qfi_close(None),
            // R1: Klick auf den Dateinamen der Schnellinfo öffnet ihren Ordner (wie
            // `acPlayerRadioCapture.RecordingFileName`) [UNBESTÄTIGT, Rückfrage 486]
            "prvQFI.FileName" => {
                if let Some(t) = self.qfi_track() {
                    super::menus::open_folder(&t.path);
                }
            }
            // R1 (Katalog): Schnellinfo der laufenden Datei an der Maus
            "acPlayableFileShowFileInfoAtCursor" => r.redraw |= self.qfi_show_playing(),
            // R2 (BUG-056): Hauptfenster in den Infobereich (ohne Infobereich minimieren)
            // [UNBESTÄTIGT, Rückfrage 487]
            "TrayControl.MinimizedToTray" => {
                if self.desktop.as_ref().is_some_and(|d| d.tray_available()) {
                    self.set_hidden(true, r);
                } else {
                    r.minimize = true;
                }
            }
            "TrayControl.RestoreFromTray" => {
                if self.hidden {
                    self.set_hidden(false, r);
                }
                r.raise = true;
                if !self.forms.tray_pin {
                    r.redraw |= self.close_tray_control();
                }
            }
            "TrayControl.Pin" => {
                self.forms.tray_pin = !self.forms.tray_pin;
                r.redraw |= self.update();
            }
            "TrayControl.StayOnTop" => {
                self.forms.tray_on_top = !self.forms.tray_on_top;
                if let Some(p) = self.forms.tray.as_mut() {
                    p.generation += 1;
                }
                r.redraw |= self.update();
            }
            _ => return false,
        }
        true
    }

    /// Cover eines Playlist-Eintrags (R2c, BUG-055): Podcast-Folge – Bild der geladenen
    /// Datei, sonst Bild der Folge bzw. des Podcasts (aus dem Bildspeicher); Sender – Logo
    /// (Radio-Browser, Favoriten); Datei – eingebettet bzw. Ordnerbild. Sonst nichts (der
    /// Platzhalter des Skins), nie das Cover des laufenden Titels.
    pub(super) fn entry_cover(&self, t: &TrackData) -> Option<jam_skin_engine::CoverArt> {
        let path = &t.path;
        if let Some((img, sub_img, file)) = self.pc.lib.as_ref().and_then(|l| {
            let (k, g) = l.locate(path)?;
            let s = &l.subs[k];
            let e = s.episodes.iter().find(|e| e.guid == g)?;
            Some((e.image.clone(), s.image.clone(), l.file_of(k, &g)))
        }) {
            if let Some(c) = file.and_then(|f| self.cover_for(&f)) {
                return Some(c);
            }
            return crate::rbrowser::logo(&img)
                .or_else(|| crate::rbrowser::logo(&sub_img))
                .map(jam_skin_engine::CoverArt);
        }
        if t.stream || path.to_str().is_some_and(|p| p.contains("://")) {
            return crate::rbrowser::stream_logo(path).map(jam_skin_engine::CoverArt);
        }
        self.cover_for(path)
    }

    /// Eintrag der offenen Schnellinfo (bzw. die laufende Datei, R1).
    fn qfi_track(&self) -> Option<TrackData> {
        let (k, _) = self.forms.hover.shown?;
        if self.forms.hover.playing {
            return self.state.track.clone();
        }
        self.state.playlist.get(k).cloned()
    }

    /// R1 (`acPlayableFileShowFileInfoAtCursor`, Katalog „Infokarte der laufenden Datei am
    /// Mauszeiger“): Schnellinfo der laufenden Datei an der letzten Maus; ohne Titel bzw.
    /// ohne `QFI` im Skin nichts. Schließt wie sonst bei Klick, Mausrad, Taste und Verlassen
    /// des Fensters, nicht beim Bewegen außerhalb der Einträge.
    pub(super) fn qfi_show_playing(&mut self) -> bool {
        let Some(size) = self.forms.qfi.as_ref().map(SkinPane::size) else {
            return false;
        };
        if self.state.track.is_none() {
            return false;
        }
        let h = &mut self.forms.hover;
        let (window, mouse) = h.last_mouse;
        h.pending = None;
        h.close_at = None;
        h.blocked = None;
        h.playing = true;
        h.shown = Some((
            self.state.playlist_current.unwrap_or(0),
            qfi_position(mouse, size, self.forms.screen),
        ));
        h.from = (window, mouse);
        h.shown_from = (window, mouse);
        if let Some(p) = self.forms.qfi.as_mut() {
            p.generation += 1;
        }
        self.update();
        true
    }

    pub(super) fn copy_text(&mut self, text: &str) {
        self.forms
            .copied
            .insert(0, ("text/plain".into(), text.to_owned()));
        if self.forms.desktop_clipboard && !jam_desktop::clipboard::copy(text) {
            eprintln!("Hinweis: keine Zwischenablage (wl-copy, xclip oder xsel fehlt)");
        }
    }

    fn copy_file(&mut self, path: &Path) {
        self.forms.copied.insert(
            0,
            (
                "text/uri-list".into(),
                jam_desktop::clipboard::uri_list(path),
            ),
        );
        if self.forms.desktop_clipboard && !jam_desktop::clipboard::copy_file(path) {
            eprintln!("Hinweis: keine Zwischenablage (wl-copy, xclip oder xsel fehlt)");
        }
    }

    /// Zuletzt kopiert (Inhaltsart, Text), für Tests.
    #[cfg(test)]
    pub fn last_copied(&self) -> Option<&(String, String)> {
        self.forms.copied.first()
    }

    /// Schnellinfo schließen; `block` sperrt das Verweilen über diesem Eintrag, bis die Maus
    /// einen anderen erreicht. `true`, wenn eine offen war.
    pub(super) fn qfi_close(&mut self, block: Option<usize>) -> bool {
        let h = &mut self.forms.hover;
        let was = h.shown.take().is_some();
        h.playing = false;
        h.close_at = None;
        if block.is_some() {
            h.pending = None;
            h.blocked = block;
        }
        if was {
            if let Some(p) = self.forms.qfi.as_mut() {
                p.generation += 1;
            }
            self.update();
        }
        was
    }

    /// Mausereignis im Hauptfenster (`window` = `None`) bzw. in der abgelösten Playlist:
    /// Verweilen über einem Eintrag beginnt, Verlassen, Klick und Mausrad schließen. `true`,
    /// wenn sich die Fenster ändern.
    pub(super) fn qfi_hover(&mut self, window: Option<u64>, event: PointerEvent) -> bool {
        if !self.forms.qfi_enabled || !self.has_quick_info() {
            return false;
        }
        let under = |me: &FormWindow, x: i32, y: i32| -> Option<usize> {
            match window {
                None => me.form.playlist_item_at(x, y),
                Some(winlayout::PL_KEY) => {
                    let name = &me.pl.as_ref()?.name;
                    me.form.undocked_form(name)?.playlist_item_at(x, y)
                }
                _ => None,
            }
        };
        match event {
            PointerEvent::Moved(x, y) => {
                let entry = under(self, x, y);
                let origin = match window {
                    None => self.main_pos.unwrap_or(self.forms.origin),
                    _ => self.pl.as_ref().and_then(|p| p.pos).unwrap_or_default(),
                };
                let mouse = (origin.0 + x, origin.1 + y);
                let h = &mut self.forms.hover;
                h.last_mouse = (window, mouse);
                // R1: die Infokarte der laufenden Datei bleibt beim Bewegen
                if h.playing && h.shown.is_some() {
                    return false;
                }
                if h.blocked.is_some() && h.blocked != entry {
                    h.blocked = None;
                }
                match entry {
                    Some(k) if h.blocked == Some(k) => {}
                    Some(k) => {
                        if h.shown.is_some_and(|(s, _)| s == k) {
                            h.close_at = None;
                        } else if h.pending.is_none_or(|(p, _, _)| p != k) {
                            h.pending = Some((k, Instant::now(), mouse));
                            h.from = (window, mouse);
                            if h.shown.is_some() && h.close_at.is_none() {
                                h.close_at = Some(Instant::now());
                            }
                        } else if let Some(p) = h.pending.as_mut() {
                            p.2 = mouse;
                            h.from = (window, mouse);
                        }
                    }
                    None => {
                        h.pending = None;
                        if h.shown.is_some() && h.close_at.is_none() {
                            h.close_at = Some(Instant::now());
                        }
                    }
                }
                false
            }
            PointerEvent::Left => {
                let h = &mut self.forms.hover;
                h.pending = None;
                if h.shown.is_some() && h.close_at.is_none() {
                    h.close_at = Some(Instant::now());
                }
                false
            }
            PointerEvent::Pressed(x, y, _)
            | PointerEvent::DoubleClicked(x, y)
            | PointerEvent::Wheel(x, y, _) => {
                let entry = under(self, x, y);
                self.qfi_close(entry.or(Some(usize::MAX)))
            }
            _ => false,
        }
    }

    /// Taste: Schnellinfo schließen.
    pub(super) fn qfi_key(&mut self) -> bool {
        let entry = self.forms.hover.pending.map(|(k, _, _)| k);
        self.qfi_close(entry.or(self.forms.hover.shown.map(|(k, _)| k)))
    }

    /// Wartet die Schnellinfo auf den Takt (Verweilen oder Schließen)?
    pub(super) fn qfi_waiting(&self) -> bool {
        let h = &self.forms.hover;
        (h.pending.is_some() && h.shown.is_none()) || h.close_at.is_some()
    }

    /// Takt der Schnellinfo zum Zeitpunkt `now`: zeigen nach [`QFI_DELAY`], schließen nach
    /// [`QFI_GRACE`]. `true` bei Änderung.
    pub(super) fn qfi_tick_at(&mut self, now: Instant) -> bool {
        let mut changed = false;
        if self
            .forms
            .hover
            .close_at
            .is_some_and(|t| now.duration_since(t) >= QFI_GRACE)
        {
            changed |= self.qfi_close(None);
        }
        let size = self.forms.qfi.as_ref().map(SkinPane::size);
        let h = &mut self.forms.hover;
        if let (Some((k, t, mouse)), None, Some(size)) = (h.pending, h.shown, size) {
            if now.duration_since(t) >= QFI_DELAY && self.forms.qfi_enabled {
                h.shown = Some((k, qfi_position(mouse, size, self.forms.screen)));
                h.shown_from = h.from;
                h.pending = None;
                h.close_at = None;
                if let Some(p) = self.forms.qfi.as_mut() {
                    p.generation += 1;
                }
                self.update();
                changed = true;
            }
        }
        changed
    }

    /// Offene Tray-Steuerung mit Pegelanzeigen (braucht den Takt der Visualisierung)?
    pub(super) fn tray_has_gauges(&self) -> bool {
        self.forms
            .tray
            .as_ref()
            .is_some_and(|p| p.open && p.form.has_level_gauge())
    }

    /// Ein Bild der Pegel in der Tray-Steuerung; `true` bei Änderung.
    pub(super) fn tray_visual_step(&mut self, input: &jam_skin_engine::VisualInput<'_>) -> bool {
        let Some(p) = self.forms.tray.as_mut().filter(|p| p.open) else {
            return false;
        };
        let changed = p.form.visual_step(input);
        if changed {
            p.generation += 1;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artist: &str, album: &str, date: &str) -> TrackData {
        let opt = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        TrackData {
            path: PathBuf::from("/m/datei.flac"),
            title: opt(title),
            artist: opt(artist),
            album: opt(album),
            date: opt(date),
            ..TrackData::default()
        }
    }

    #[test]
    fn copy_info_line() {
        assert_eq!(
            copy_info_text(&track("Titel", "Interpret", "Album", "2001-05-02")),
            "Interpret – Titel (Album, 2001)"
        );
        assert_eq!(
            copy_info_text(&track("Titel", "Interpret", "", "")),
            "Interpret – Titel"
        );
        assert_eq!(
            copy_info_text(&track("Titel", "", "", "1999")),
            "Titel (1999)"
        );
        assert_eq!(copy_info_text(&track("", "", "A", "")), "datei.flac (A)");
    }

    #[test]
    fn positions_stay_on_screen() {
        let screen = (0, 0, 1600, 1000);
        // §2: Pandemic 328×170 mittig auf 1600×1000
        assert_eq!(centered(screen, (328, 170)), (636, 415));
        assert_eq!(centered((100, 50, 800, 600), (200, 100)), (400, 300));
        // Schnellinfo rechts unterhalb, am Rand links bzw. oberhalb
        assert_eq!(qfi_position((100, 100), (140, 40), screen), (112, 118));
        assert_eq!(
            qfi_position((1590, 990), (140, 40), screen),
            (1590 - 12 - 140, 990 - 12 - 40)
        );
        let p = qfi_position((5, 5), (2000, 40), screen);
        assert_eq!(p.0, 0, "zu breit: am linken Rand");
        // Tray-Steuerung: unten an der Maus darüber, oben darunter, ohne Maus unten rechts
        assert_eq!(
            tray_position(Some((1500, 990)), (100, 30), screen),
            (1450, 990 - 8 - 30)
        );
        assert_eq!(tray_position(Some((800, 5)), (100, 30), screen), (750, 13));
        assert_eq!(
            tray_position(Some((1595, 5)), (100, 30), screen),
            (1500, 13)
        );
        assert_eq!(
            tray_position(None, (100, 30), screen),
            (1600 - 108, 1000 - 38)
        );
    }

    use super::super::tests_support::wav;
    use super::super::{load_skin, MAIN_FORM};
    use crate::testskin;
    use jam_render::window::{PointerButton, WindowContent, MAX_WINDOW_SIDE};
    use jam_session::Session;

    const ENV: PopupEnv = PopupEnv {
        origin: (100, 100),
        screen: (0, 0, 1000, 800),
        positions: true,
        pointer: None,
    };

    /// Fenster mit dem Skin `skin` und fünf Titeln „Eins“ … „Fünf“; Lagen setzbar (X11).
    fn window(tag: &str, skin: &[u8]) -> (FormWindow, PathBuf) {
        use jam_audio::Player;
        use jam_core::AudioSpec;

        let dir = std::env::temp_dir().join(format!("jam-v3-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lieder")).unwrap();
        for (n, t) in ["Eins", "Zwei", "Drei", "Vier", "Fünf"].iter().enumerate() {
            wav(&dir.join(format!("lieder/{}.wav", n + 1)), 8000, 5, t);
        }
        let (skin, _) = load_skin(skin).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.set_opener(Box::new(|| {
            let (p, mut pipe) = Player::offline(AudioSpec::new(8000, 1));
            p.set_volume(0.0);
            // Ausgabe abnehmen, damit Titel beginnen (höchstens 20 s)
            std::thread::spawn(move || {
                let mut buf = vec![0f32; 160];
                for _ in 0..2000 {
                    pipe.pull(&mut buf);
                    std::thread::sleep(Duration::from_millis(10));
                }
            });
            Ok(Session::new(p, 1))
        }));
        win.dropped(vec![dir.join("lieder")]);
        win.render((120, 250));
        win.forms.desktop_clipboard = false;
        win.extra_windows(&ENV);
        (win, dir)
    }

    /// Eine Zeile (y bei x = 50) über Eintrag `k` der Playlist im Hauptfenster.
    fn y_of(w: &FormWindow, k: usize) -> i32 {
        (0..250)
            .find(|&y| w.form.playlist_item_at(50, y) == Some(k))
            .unwrap_or_else(|| panic!("Eintrag {k} nicht sichtbar"))
    }

    fn spec(w: &mut FormWindow, key: u64) -> Option<ExtraSpec> {
        w.extra_windows(&ENV).into_iter().find(|s| s.key == key)
    }

    fn texts(w: &mut FormWindow, key: u64) -> Vec<String> {
        let size = spec(w, key).unwrap().size;
        w.render_extra(key, size).unwrap();
        w.pane_form(key)
            .unwrap()
            .texts()
            .into_iter()
            .map(|t| t.text)
            .collect()
    }

    fn press(w: &mut FormWindow, key: u64, (x, y, bw, bh): (i32, i32, i32, i32)) -> Reaction {
        // Layout wie im Fenster
        if let Some(s) = spec(w, key) {
            w.render_extra(key, s.size);
        }
        let (cx, cy) = (x + bw / 2, y + bh / 2);
        w.extra_pointer(key, PointerEvent::Moved(cx, cy));
        w.extra_pointer(key, PointerEvent::Pressed(cx, cy, PointerButton::Left));
        w.extra_pointer(key, PointerEvent::Released(cx, cy, PointerButton::Left))
    }

    /// Wiedergabe starten und warten, bis der Titel läuft.
    fn play(w: &mut FormWindow) {
        assert!(w.session().unwrap().play());
        let start = Instant::now();
        while w.state().track.is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "Titel beginnt nicht"
            );
            std::thread::sleep(Duration::from_millis(10));
            w.tick();
        }
    }

    /// Zeigen nach dem Verweilen (Zeit vorgestellt).
    fn dwell(w: &mut FormWindow) {
        let t = w.forms.hover.pending.expect("Verweilen läuft").1;
        assert!(w.qfi_tick_at(t + QFI_DELAY));
    }

    /// Testfall 1: Infobox zeigt den Titel des laufenden Eintrags, öffnet mittig; Knöpfe
    /// kopieren Info und Datei, Tags bearbeiten öffnet die Dateiinfo, Schließen schließt.
    #[test]
    fn infobox_centered_with_title_and_buttons() {
        let (mut win, dir) = window("ib", &testskin::acs5_forms());
        assert!(win.has_infobox());
        let item = win
            .main_menu()
            .into_iter()
            .find(|i| i.id == "infobox")
            .unwrap();
        assert!(item.enabled);
        assert_eq!(item.mark, jam_skin_engine::menu::Mark::None);
        play(&mut win);
        win.run_menu_command("infobox");
        assert!(win.infobox_open());
        let s = spec(&mut win, INFOBOX_KEY).expect("Infobox offen");
        assert_eq!(s.size, testskin::INFOBOX_SIZE);
        // mittig (W3: Testskin-Infobox 160×100)
        assert_eq!(s.pos, Some((420, 350)), "mittig auf 1000×800");
        assert!(texts(&mut win, INFOBOX_KEY).contains(&"Eins".to_owned()));
        let item = win
            .main_menu()
            .into_iter()
            .find(|i| i.id == "infobox")
            .unwrap();
        assert_eq!(item.mark, jam_skin_engine::menu::Mark::Check);
        press(&mut win, INFOBOX_KEY, testskin::INFOBOX_BUTTONS[1]);
        assert_eq!(
            win.last_copied().map(|c| c.1.as_str()),
            Some("Eins"),
            "nur der Titel ist bekannt"
        );
        press(&mut win, INFOBOX_KEY, testskin::INFOBOX_BUTTONS[2]);
        let (mime, text) = win.last_copied().unwrap().clone();
        assert_eq!(mime, "text/uri-list");
        assert!(
            text.starts_with("file:///") && text.ends_with("/lieder/1.wav\r\n"),
            "{text}"
        );
        press(&mut win, INFOBOX_KEY, testskin::INFOBOX_BUTTONS[0]);
        assert!(win.info_pane().is_some(), "Dateiinfo offen");
        // Lage merken, Schließen-Knopf, Wiederöffnen an der gemerkten Lage
        win.extra_moved(INFOBOX_KEY, (30, 40));
        press(&mut win, INFOBOX_KEY, testskin::INFOBOX_BUTTONS[3]);
        assert!(!win.infobox_open());
        assert!(spec(&mut win, INFOBOX_KEY).is_none());
        win.run_menu_command("infobox");
        assert_eq!(spec(&mut win, INFOBOX_KEY).unwrap().pos, Some((30, 40)));
        let l = win.window_layout();
        assert!(l.infobox_open);
        assert_eq!(l.infobox.map(|g| (g.x, g.y)), Some((30, 40)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Liedtext aus dem Tag als `prvPlayingFileInfo.LiveLyrics`.
    #[test]
    fn infobox_lyrics_from_tag() {
        let (mut win, dir) = window("lyr", &testskin::acs5_forms());
        let path = dir.join("lieder/1.wav");
        let info = jam_tags::fileinfo::read(&path).unwrap();
        let fields = jam_tags::fileinfo::TagFields {
            title: "Eins".into(),
            lyrics: "La la la".into(),
            ..info.tags.clone()
        };
        jam_tags::fileinfo::write_tags(&path, info.stamp, &fields).unwrap();
        play(&mut win);
        win.run_menu_command("infobox");
        assert_eq!(win.state().lyrics.as_deref(), Some("La la la"));
        assert!(texts(&mut win, INFOBOX_KEY).contains(&"La la la".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// V5 (Antwort 212): Die Bildlaufleiste des Liedtexts (Container an
    /// `IBLyricsArea.ScrollBarVert`) erscheint nur, wenn der Liedtext höher als die Ansicht ist;
    /// ohne Liedtext nimmt der Text die ganze Breite ein.
    #[test]
    fn infobox_lyrics_bar_only_when_needed() {
        let (mut win, dir) = window("lyrbar", &testskin::acs5_forms());
        let bar_of = |w: &mut FormWindow| {
            let size = spec(w, INFOBOX_KEY).unwrap().size;
            w.render_extra(INFOBOX_KEY, size).unwrap();
            let f = w.pane_form(INFOBOX_KEY).unwrap();
            let k = |name: &str| {
                f.nodes()
                    .iter()
                    .position(|n| n.name.as_deref() == Some(name))
                    .unwrap()
            };
            let (bar, area) = (&f.nodes()[k("IBLyricsBar")], &f.nodes()[k("IBLyricsArea")]);
            (bar.visible.then_some(bar.rect), area.rect.w)
        };
        play(&mut win);
        win.run_menu_command("infobox");
        assert_eq!(bar_of(&mut win), (None, 150));
        // langer Liedtext für den laufenden Titel
        let path = win.state().track.as_ref().unwrap().path.clone();
        let info = jam_tags::fileinfo::read(&path).unwrap();
        let fields = jam_tags::fileinfo::TagFields {
            lyrics: (1..=6).map(|k| format!("Zeile {k}\n")).collect(),
            ..info.tags.clone()
        };
        jam_tags::fileinfo::write_tags(&path, info.stamp, &fields).unwrap();
        win.forms.lyrics = None;
        win.update();
        let (x, y, w, h) = testskin::INFOBOX_LYRICS_BAR;
        let (bar, area_w) = bar_of(&mut win);
        assert_eq!(bar, Some(jam_render::Rect::new(x, y, w, h)));
        assert_eq!(area_w, 150 - w);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// W4: Der Liedtext der Infobox blättert mit dem Rad (drei Zeilen je Raste) und nach einem
    /// Klick hinein mit den Tasten; der Schieber der Leiste folgt. Fokusverlust beendet die
    /// Tastenannahme.
    /// W5 (Antwort 230): LRC-Liedtext erscheint in der Infobox ohne Zeitmarken und
    /// Kennungszeilen; der Tag bleibt unverändert.
    #[test]
    fn infobox_hides_lrc_times() {
        let (mut win, dir) = window("lrc", &testskin::acs5_forms());
        play(&mut win);
        win.run_menu_command("infobox");
        let path = win.state().track.as_ref().unwrap().path.clone();
        let info = jam_tags::fileinfo::read(&path).unwrap();
        let lrc = "[ar:Jemand]\n[ti:Lied]\n[00:01.00]Zeile eins\n[00:04.50][01:00.00]Zeile zwei";
        let fields = jam_tags::fileinfo::TagFields {
            lyrics: lrc.into(),
            ..info.tags.clone()
        };
        jam_tags::fileinfo::write_tags(&path, info.stamp, &fields).unwrap();
        win.forms.lyrics = None;
        win.update();
        assert_eq!(
            win.state().lyrics.as_deref(),
            Some("Zeile eins\nZeile zwei")
        );
        let shown = texts(&mut win, INFOBOX_KEY);
        assert!(shown.iter().any(|t| t == "Zeile eins"), "{shown:?}");
        assert!(!shown.iter().any(|t| t.contains("[00:")), "{shown:?}");
        let back = jam_tags::fileinfo::read(&path).unwrap();
        assert_eq!(back.tags.lyrics, lrc, "gespeicherter Text unverändert");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn infobox_lyrics_scroll() {
        let (mut win, dir) = window("lyrscroll", &testskin::acs5_forms());
        play(&mut win);
        win.run_menu_command("infobox");
        let path = win.state().track.as_ref().unwrap().path.clone();
        let info = jam_tags::fileinfo::read(&path).unwrap();
        let fields = jam_tags::fileinfo::TagFields {
            lyrics: (1..=12).map(|k| format!("Zeile {k}\n")).collect(),
            ..info.tags.clone()
        };
        jam_tags::fileinfo::write_tags(&path, info.stamp, &fields).unwrap();
        win.forms.lyrics = None;
        win.update();
        let size = spec(&mut win, INFOBOX_KEY).unwrap().size;
        let thumb = testskin::px(0, 0, 220);
        // (Bildlauf, Zeilenhöhe, größter Bildlauf, Oberkante des Schiebers)
        let state = |w: &mut FormWindow| {
            let s = w.render_extra(INFOBOX_KEY, size).unwrap();
            let f = w.pane_form(INFOBOX_KEY).unwrap();
            let a = f
                .nodes()
                .iter()
                .position(|n| n.name.as_deref() == Some("IBLyricsArea"))
                .unwrap();
            let (bx, by, _, bh) = testskin::INFOBOX_LYRICS_BAR;
            let top = (by..by + bh).find(|&y| s.pixel(bx + 5, y) == Some(thumb));
            (
                f.scroll_view_offset(a),
                f.scroll_view_line(a),
                f.scroll_view_max(a),
                top,
            )
        };
        let (off, lh, max, top) = state(&mut win);
        assert_eq!(off, 0);
        let first_line = |w: &mut FormWindow| {
            texts(w, INFOBOX_KEY)
                .into_iter()
                .find(|t| t.starts_with("Zeile"))
        };
        assert_eq!(
            first_line(&mut win).as_deref(),
            Some("Zeile 1"),
            "je Zeile ein Text"
        );
        assert_eq!(max, 12 * lh - 14);
        let (bx, by, _, bh) = testskin::INFOBOX_LYRICS_BAR;
        assert_eq!(top, Some(by));
        // Rad über dem Text: drei Zeilen
        let (x, y) = (40, by + 7);
        win.extra_pointer(INFOBOX_KEY, PointerEvent::Wheel(x, y, -1.0));
        let (off, _, _, top) = state(&mut win);
        assert_eq!(off, 3 * lh);
        assert_eq!(first_line(&mut win).as_deref(), Some("Zeile 4"));
        let free = bh - 8;
        assert_eq!(top, Some(by + free * off / max));
        // über der Leiste ebenso, bis zum Ende
        win.extra_pointer(INFOBOX_KEY, PointerEvent::Wheel(bx + 5, y, -20.0));
        let (off, _, _, top) = state(&mut win);
        assert_eq!(off, max);
        assert_eq!(top, Some(by + free));
        // Tasten erst nach Klick hinein
        assert!(!win.extra_wants_keys(INFOBOX_KEY));
        win.extra_pointer(
            INFOBOX_KEY,
            PointerEvent::Pressed(x, y, PointerButton::Left),
        );
        win.extra_pointer(
            INFOBOX_KEY,
            PointerEvent::Released(x, y, PointerButton::Left),
        );
        assert!(win.extra_wants_keys(INFOBOX_KEY));
        win.extra_key(INFOBOX_KEY, Some(Key::Home), None);
        assert_eq!(state(&mut win).0, 0);
        win.extra_key(INFOBOX_KEY, Some(Key::Down), None);
        assert_eq!(state(&mut win).0, lh);
        win.extra_key(INFOBOX_KEY, Some(Key::End), None);
        assert_eq!(state(&mut win).0, max);
        win.extra_focus(INFOBOX_KEY, false);
        assert!(!win.extra_wants_keys(INFOBOX_KEY));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Testfall 2: Schnellinfo für Eintrag 3 nach 1 s Verweilen neben der Maus, mit dessen
    /// Dateinamen; Wegbewegen, Klick und Taste schließen; abschaltbar.
    #[test]
    fn quick_info_after_dwell() {
        let (mut win, dir) = window("qfi", &testskin::acs5_forms());
        assert!(win.has_quick_info());
        let y = y_of(&win, 2);
        win.pointer(PointerEvent::Moved(50, y));
        assert!(win.qfi_waiting());
        let t0 = win.forms.hover.pending.unwrap().1;
        assert!(!win.qfi_tick_at(t0 + Duration::from_millis(900)));
        assert!(spec(&mut win, QFI_KEY).is_none(), "noch nicht");
        assert!(win.qfi_tick_at(t0 + QFI_DELAY));
        let s = spec(&mut win, QFI_KEY).expect("Schnellinfo");
        assert!(s.on_top && s.passive);
        assert_eq!(s.size, testskin::QFI_SIZE);
        // Maus im Bildschirm: Ursprung (100, 100) + (50, y), rechts unterhalb
        assert_eq!(
            s.pos,
            Some((100 + 50 + QFI_OFFSET.0, 100 + y + QFI_OFFSET.1))
        );
        assert_eq!(win.state().qfi.as_ref().map(|t| t.index), Some(3));
        assert!(texts(&mut win, QFI_KEY).contains(&"3.wav".to_owned()));
        // Info kopieren über `prvQFI` (Eintrag 3)
        win.commands.push(super::super::Command::Action(
            "prvQFI.ActionCopyInfo".into(),
        ));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        assert_eq!(win.last_copied().map(|c| c.1.as_str()), Some("Drei"));
        // Wegbewegen auf einen anderen Eintrag: schließt nach der Gnadenfrist
        let y4 = y_of(&win, 3);
        win.pointer(PointerEvent::Moved(50, y4));
        let tc = win.forms.hover.close_at.expect("Schließen fällig");
        assert!(win.qfi_tick_at(tc + QFI_GRACE));
        assert!(spec(&mut win, QFI_KEY).is_none());
        assert!(win.state().qfi.is_none());
        // Maus in die Schnellinfo hält sie offen; Verlassen schließt
        dwell(&mut win);
        assert!(spec(&mut win, QFI_KEY).is_some());
        win.pointer(PointerEvent::Left);
        win.extra_pointer(QFI_KEY, PointerEvent::Moved(5, 5));
        assert!(win.forms.hover.close_at.is_none());
        win.extra_pointer(QFI_KEY, PointerEvent::Left);
        let tc = win.forms.hover.close_at.unwrap();
        win.qfi_tick_at(tc + QFI_GRACE);
        assert!(spec(&mut win, QFI_KEY).is_none());
        // Klick schließt und sperrt den Eintrag bis zum Wechsel
        win.pointer(PointerEvent::Moved(50, y));
        dwell(&mut win);
        win.pointer(PointerEvent::Pressed(50, y, PointerButton::Left));
        win.pointer(PointerEvent::Released(50, y, PointerButton::Left));
        assert!(win.forms.hover.shown.is_none());
        win.pointer(PointerEvent::Moved(51, y));
        assert!(!win.qfi_waiting(), "gesperrt");
        // Mausrad schließt
        win.pointer(PointerEvent::Moved(50, y4));
        dwell(&mut win);
        win.pointer(PointerEvent::Wheel(50, y4, -1.0));
        assert!(win.forms.hover.shown.is_none());
        // Taste schließt
        win.pointer(PointerEvent::Moved(50, y));
        dwell(&mut win);
        win.key(jam_render::window::Key::Down);
        assert!(win.forms.hover.shown.is_none());
        // abschalten über das Hauptmenü (Vorgabe an)
        let item = win.main_menu().into_iter().find(|i| i.id == "qfi").unwrap();
        assert_eq!(item.mark, jam_skin_engine::menu::Mark::Check);
        win.run_menu_command("qfi");
        let y1 = y_of(&win, 0);
        win.pointer(PointerEvent::Moved(50, y1));
        assert!(!win.qfi_waiting());
        assert!(win.window_layout().quick_info_off);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Kopfzeilen lösen keine Schnellinfo aus; unter Wayland (keine Fensterlagen) hängt sie
    /// als Popup an der Maus im Hauptfenster (V6).
    #[test]
    fn quick_info_not_on_headers_popup_on_wayland() {
        let (mut win, dir) = window("qfih", &testskin::acs5_forms());
        let first = y_of(&win, 0);
        // Zeilen über dem ersten Eintrag (Kopfzeile der Gruppe) zählen nicht
        for y in testskin::WINDOW_TOP..first {
            win.pointer(PointerEvent::Moved(50, y));
            assert!(!win.qfi_waiting(), "y = {y}");
        }
        let wayland = PopupEnv {
            positions: false,
            origin: (0, 0),
            screen: (0, 0, MAX_WINDOW_SIDE, MAX_WINDOW_SIDE),
            ..ENV
        };
        win.extra_windows(&wayland);
        assert!(win.has_quick_info());
        let item = win.main_menu().into_iter().find(|i| i.id == "qfi").unwrap();
        assert!(item.enabled);
        let y = y_of(&win, 1);
        win.pointer(PointerEvent::Moved(50, y));
        assert!(win.qfi_waiting());
        dwell(&mut win);
        let s = win
            .extra_windows(&wayland)
            .into_iter()
            .find(|s| s.key == QFI_KEY)
            .expect("Schnellinfo");
        let (ox, oy) = QFI_OFFSET;
        assert_eq!(
            s.anchor,
            Some(Anchor {
                parent: None,
                rect: (50 - ox, y - oy, 2 * ox as u32, 2 * oy as u32),
                side: AnchorSide::BelowRight,
            })
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Testfall 3 und Punkt 4: Skin ohne die Formulare: Einträge ausgegraut, keine
    /// Schnellinfo, kein Fehler.
    #[test]
    fn skin_without_forms() {
        let (mut win, dir) = window("none", &testskin::acs5_playlist());
        assert!(!win.has_infobox() && !win.has_quick_info() && !win.has_tray_control());
        let m = win.main_menu();
        for id in ["infobox", "qfi"] {
            assert!(!m.iter().find(|i| i.id == id).unwrap().enabled, "{id}");
        }
        let y = y_of(&win, 2);
        win.pointer(PointerEvent::Moved(50, y));
        assert!(!win.qfi_waiting());
        assert!(!win.show_tray_control());
        win.run_menu_command("infobox");
        assert!(win.extra_windows(&ENV).is_empty());
        assert!(win.commands.unknown().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Tray-Steuerung: Lage an der Maus, Umschalter, Wiederherstellen, Fokusverlust, Pegel.
    #[test]
    fn tray_control_pins_focus_and_levels() {
        let (mut win, dir) = window("tray", &testskin::acs5_forms());
        assert!(win.has_tray_control());
        assert!(win.show_tray_control());
        assert!(win.wants_screen_pointer());
        let s = win
            .extra_windows(&PopupEnv {
                pointer: Some((990, 790)),
                ..ENV
            })
            .into_iter()
            .find(|s| s.key == TRAY_KEY)
            .unwrap();
        assert!(s.standalone && !s.on_top);
        assert_eq!(s.size, testskin::TRAY_SIZE);
        assert_eq!(
            s.pos,
            Some((900, 790 - TRAY_MARGIN - testskin::TRAY_SIZE.1 as i32))
        );
        assert!(!win.wants_screen_pointer());
        // Im Vordergrund und Anheften als Umschalter
        press(&mut win, TRAY_KEY, testskin::TRAY_BUTTONS[2]);
        assert!(spec(&mut win, TRAY_KEY).unwrap().on_top);
        // H5d: `PinChildren` schaltet denselben Zustand (Rückfrage 477)
        assert!(super::super::Handler(win.commands.clone()).execute("TrayControl.PinChildren"));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        assert!(!spec(&mut win, TRAY_KEY).unwrap().on_top);
        assert!(super::super::Handler(win.commands.clone()).execute("TrayControlFlow.PinChildren"));
        win.run_commands(&mut r);
        assert!(spec(&mut win, TRAY_KEY).unwrap().on_top);
        press(&mut win, TRAY_KEY, testskin::TRAY_BUTTONS[1]);
        assert!(win.forms.tray_pin && win.state().tray_pin);
        win.extra_focus(TRAY_KEY, false);
        assert!(win.tray_control_open(), "nie fokussiert: bleibt offen");
        win.extra_focus(TRAY_KEY, true);
        win.extra_focus(TRAY_KEY, false);
        assert!(win.tray_control_open(), "angeheftet bleibt offen");
        press(&mut win, TRAY_KEY, testskin::TRAY_BUTTONS[1]);
        win.extra_focus(TRAY_KEY, true);
        win.extra_focus(TRAY_KEY, false);
        assert!(!win.tray_control_open(), "Fokusverlust schließt");
        // Wiederherstellen zeigt das versteckte Hauptfenster
        win.show_tray_control();
        win.hidden = true;
        let r = press(&mut win, TRAY_KEY, testskin::TRAY_BUTTONS[0]);
        assert_eq!(r.visible, Some(true));
        assert!(r.raise && !win.hidden);
        assert!(!win.tray_control_open());
        // Pegel (Rückfrage 205): gkSequence mit 3 Einzelbildern
        win.show_tray_control();
        win.extra_windows(&ENV);
        assert!(win.tray_has_gauges());
        let frames = vec![[0.9f32, 0.3]; 400];
        let input = jam_skin_engine::VisualInput {
            frames: Some(&frames),
            sample_rate: 8000,
            stopped: false,
        };
        assert!(win.tray_visual_step(&input));
        let px = |w: &mut FormWindow, (x, y, _, _): (i32, i32, i32, i32)| {
            let f = w
                .render_extra(TRAY_KEY, testskin::TRAY_SIZE)
                .unwrap()
                .to_frame();
            f[((y + 2) as u32 * testskin::TRAY_SIZE.0 + (x + 2) as u32) as usize].to_le_bytes()
        };
        assert_eq!(
            px(&mut win, testskin::TRAY_GAUGES[0]),
            testskin::GAUGE_FRAMES[2]
        );
        assert_eq!(
            px(&mut win, testskin::TRAY_GAUGES[1]),
            testskin::GAUGE_FRAMES[1]
        );
        // leiser: fällt langsam; gestoppt: sofort Einzelbild 0
        let quiet = vec![[0.0f32, 0.0]; 400];
        win.tray_visual_step(&jam_skin_engine::VisualInput {
            frames: Some(&quiet),
            sample_rate: 8000,
            stopped: false,
        });
        let l = win.pane_form(TRAY_KEY).unwrap().levels();
        assert!(
            (l[0] - (0.9 - jam_skin_engine::LEVEL_FALL)).abs() < 1e-6,
            "{l:?}"
        );
        win.tray_visual_step(&jam_skin_engine::VisualInput {
            frames: None,
            sample_rate: 0,
            stopped: true,
        });
        assert_eq!(
            px(&mut win, testskin::TRAY_GAUGES[0]),
            testskin::GAUGE_FRAMES[0]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Fläche einfarbig als PNG.
    fn png(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
        // `c` wie [`testskin::px`] (BGRA)
        let px: Vec<u8> = (0..w * h).flat_map(|_| [c[2], c[1], c[0], 255]).collect();
        jam_render::encode_png(w, h, &px).unwrap()
    }

    fn count(s: &jam_render::Surface, c: [u8; 4]) -> usize {
        s.data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == c)
            .count()
    }

    /// W3 (`skin-layout.md` v0.23 §7.20, §7.17): Bewertung in der Infobox – fünf graue Sterne
    /// beim unbewerteten Titel, Vorschau beim Überfahren, Klick setzt den Wert (Bibliothek,
    /// Titel außerhalb der Musikordner „nicht indexiert“), Playlist zeigt ihn, Klick auf den
    /// Stern des Werts setzt 0; Klick auf ein Bewertungsbild der Playlist setzt dort. Cover
    /// aus dem Ordnerbild eingepasst in Infobox und Hauptfenster; ohne Cover der Platzhalter.
    #[test]
    fn rating_and_cover_in_forms() {
        use testskin::{INFOBOX_COVER, INFOBOX_RATING, MAIN_COVER, RATE_FRAMES};

        let red = testskin::px(220, 0, 0);
        let (mut win, dir) = window("w3", &testskin::acs5_forms());
        let (lib, _) = jam_library::LibraryService::open(Some(dir.join("lib/library.json")));
        let lib = Arc::new(lib);
        win.set_library(lib.clone());
        play(&mut win);
        // angehalten: der kurze Testtitel bleibt der laufende
        win.session().unwrap().pause();
        win.update();
        let path = win.state().track.as_ref().unwrap().path.clone();
        win.run_menu_command("infobox");
        let size = testskin::INFOBOX_SIZE;
        let render = |w: &mut FormWindow| -> Surface {
            w.update();
            w.render_extra(INFOBOX_KEY, size).unwrap()
        };
        let (rx, ry, sw, _) = INFOBOX_RATING;
        let star = |s: &Surface, k: i32| s.pixel(rx + k * sw + 5, ry + 5).unwrap();
        let stars = |s: &Surface| (0..5).map(|k| star(s, k)).collect::<Vec<_>>();
        // ohne Bewertung: fünf graue Sterne; ohne Cover der Platzhalter mit Rahmen
        let s = render(&mut win);
        assert_eq!(stars(&s), vec![RATE_FRAMES[2]; 5]);
        let (cx, cy, cw, ch) = INFOBOX_COVER;
        assert_eq!(
            s.pixel(cx + cw / 2, cy + ch / 2),
            Some(testskin::COVER_PLACEHOLDER)
        );
        assert_eq!(s.pixel(cx, cy), Some(testskin::COVER_FRAME));
        assert_eq!(lib.rating(&path), None);
        // Vorschau: Maus über Stern 3
        let (mx, my) = (rx + 2 * sw + 5, ry + 5);
        win.extra_pointer(INFOBOX_KEY, PointerEvent::Moved(mx, my));
        let s = win.render_extra(INFOBOX_KEY, size).unwrap();
        assert_eq!(
            stars(&s),
            [
                RATE_FRAMES[3],
                RATE_FRAMES[3],
                RATE_FRAMES[3],
                RATE_FRAMES[2],
                RATE_FRAMES[2]
            ]
        );
        // Klick: Wert 3, gespeichert (nicht indexiert); Playlist zeigt drei Sterne
        win.extra_pointer(
            INFOBOX_KEY,
            PointerEvent::Pressed(mx, my, PointerButton::Left),
        );
        win.extra_pointer(
            INFOBOX_KEY,
            PointerEvent::Released(mx, my, PointerButton::Left),
        );
        assert_eq!(lib.rating(&path), Some(3));
        assert!(lib.read(|l| l.get(&path).unwrap().unindexed));
        assert_eq!(win.state().playlist[0].rating, Some(3));
        win.extra_pointer(INFOBOX_KEY, PointerEvent::Moved(0, 0));
        let s = render(&mut win);
        assert_eq!(
            stars(&s),
            [
                RATE_FRAMES[1],
                RATE_FRAMES[1],
                RATE_FRAMES[1],
                RATE_FRAMES[2],
                RATE_FRAMES[2]
            ]
        );
        let main = win.render((120, 250)).unwrap();
        assert_eq!(count(&main, testskin::PL_MARK_SET), 3 * 9 * 14);
        // Klick auf den Stern des Werts: 0
        win.extra_pointer(INFOBOX_KEY, PointerEvent::Moved(mx, my));
        win.extra_pointer(
            INFOBOX_KEY,
            PointerEvent::Pressed(mx, my, PointerButton::Left),
        );
        win.extra_pointer(
            INFOBOX_KEY,
            PointerEvent::Released(mx, my, PointerButton::Left),
        );
        assert_eq!(lib.rating(&path), Some(0));
        // Bewertungsbild der Playlist: fünfter Stern des ersten Eintrags
        let main = win.render((120, 250)).unwrap();
        assert_eq!(count(&main, testskin::PL_MARK_SET), 0);
        let mark = testskin::px(3, 3, 3);
        let (x0, y0) = (0..250)
            .flat_map(|y| (0..120).map(move |x| (x, y)))
            .find(|&(x, y)| main.pixel(x, y) == Some(mark))
            .expect("Bewertungsbilder");
        let (x, y) = (x0 + 4 * 9 + 4, y0 + 7);
        win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
        win.pointer(PointerEvent::Released(x, y, PointerButton::Left));
        assert_eq!(lib.rating(&path), Some(5));
        let main = win.render((120, 250)).unwrap();
        assert_eq!(count(&main, testskin::PL_MARK_SET), 5 * 9 * 14);
        // Kontextmenü der Playlist (Rechtsklick wählt Eintrag 1): Bewertung ▸ 2 Sterne
        let y = y_of(&win, 0);
        win.pointer(PointerEvent::Pressed(50, y, PointerButton::Right));
        win.pointer(PointerEvent::Released(50, y, PointerButton::Right));
        let rating = win
            .playlist_menu()
            .into_iter()
            .find(|i| i.id == "rating")
            .unwrap();
        assert!(rating.enabled);
        win.run_menu_command("rate:2");
        assert_eq!(lib.rating(&path), Some(2));
        // Cover: Ordnerbild 40×20 rot
        std::fs::write(path.parent().unwrap().join("cover.png"), png(40, 20, red)).unwrap();
        // neuer Speicher (der alte kennt „kein Cover“, solange die Datei gleich ist)
        win.set_cover_dir(Some(dir.join("covers")));
        let s = render(&mut win);
        // 40×20 in 34×34 → 34×17, mittig (y 67…83); darüber Hintergrund, kein Platzhalter
        assert_eq!(s.pixel(cx + cw / 2, cy + ch / 2), Some(red));
        assert_eq!(s.pixel(cx + 1, cy + 9), Some(red));
        assert_eq!(s.pixel(cx + cw / 2, cy + 4), Some(testskin::INFOBOX_BG));
        assert_eq!(s.pixel(cx, cy), Some(testskin::COVER_FRAME));
        // Hauptfenster: 9×20 → 9×5 rot
        let main = win.render((120, 250)).unwrap();
        let (mx, my, mw, mh) = MAIN_COVER;
        assert_eq!(main.pixel(mx + mw / 2, my + mh / 2), Some(red));
        assert_ne!(main.pixel(mx + mw / 2, my + 2), Some(red));
        // Plattenspeicher mit dem Cover (für MPRIS)
        let files = std::fs::read_dir(dir.join("covers")).unwrap().count();
        assert_eq!(files, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R1 (BUG-055): Die Schnellinfo zeigt Cover, Name und Bewertung des überfahrenen
    /// Eintrags, nicht die des laufenden; ohne eigenes Cover den Platzhalter.
    #[test]
    fn quick_info_shows_cover_of_hovered_entry() {
        let red = testskin::px(220, 0, 0);
        let blue = testskin::px(0, 0, 220);
        let (mut win, dir) = window("r1", &testskin::acs5_forms());
        std::fs::write(dir.join("lieder/cover.png"), png(40, 40, red)).unwrap();
        std::fs::create_dir_all(dir.join("blau")).unwrap();
        std::fs::create_dir_all(dir.join("ohne")).unwrap();
        wav(&dir.join("blau/6.wav"), 8000, 5, "Sechs");
        wav(&dir.join("ohne/7.wav"), 8000, 5, "Sieben");
        std::fs::write(dir.join("blau/cover.png"), png(40, 40, blue)).unwrap();
        win.dropped(vec![dir.join("blau/6.wav"), dir.join("ohne/7.wav")]);
        win.set_cover_dir(Some(dir.join("covers")));
        play(&mut win);
        win.session().unwrap().pause();
        win.render((120, 250));
        let (cx, cy, cw, ch) = testskin::QFI_COVER;
        let hover = |w: &mut FormWindow, k: usize| {
            // nur fünf Zeilen sichtbar: zum Eintrag blättern
            w.pointer(PointerEvent::Wheel(
                50,
                100,
                if k > 4 { -10.0 } else { 10.0 },
            ));
            w.render((120, 250));
            w.pointer(PointerEvent::Left);
            w.forms.hover = Hover::default();
            let y = y_of(w, k);
            w.pointer(PointerEvent::Moved(50, y));
            dwell(w);
            w.update();
            let size = spec(w, QFI_KEY).expect("Schnellinfo").size;
            let s = w.render_extra(QFI_KEY, size).unwrap();
            (s.pixel(cx + cw / 2, cy + ch / 2), texts(w, QFI_KEY))
        };
        // laufender Eintrag 0 (rot), Eintrag 5 mit eigenem blauen Cover
        let (px, names) = hover(&mut win, 5);
        assert_eq!(
            win.state().qfi.as_ref().map(|t| t.index),
            Some(6),
            "1-basiert"
        );
        assert_eq!(px, Some(blue), "Cover des überfahrenen Eintrags");
        assert!(names.contains(&"6.wav".to_owned()), "{names:?}");
        // Eintrag 6 ohne Cover: Platzhalter, nicht das laufende
        let (px, names) = hover(&mut win, 6);
        assert_eq!(px, Some(testskin::COVER_PLACEHOLDER));
        assert!(names.contains(&"7.wav".to_owned()), "{names:?}");
        // Eintrag 1 im Ordner des laufenden: dessen (rotes) Ordnerbild
        let (px, _) = hover(&mut win, 1);
        assert_eq!(px, Some(red));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// S1 (W7): Podcast-Folgen ohne Bewertung. Playlist mit einer Datei und einer Folge eines
    /// Abos: die Zeile der Folge zeigt keine Sterne (Bereich leer), die Datei fünf; Bewerten
    /// der Folge (Befehl, Menü) wirkt nicht, das Kontextmenü der Folge hat keine „Bewertung“,
    /// die der Datei schon; die Schnellinfo der Folge meldet `prvQFI.MarkAvailable` = 0.
    #[test]
    fn podcast_entries_without_rating() {
        let (mut win, dir) = window("s1", &testskin::acs5_forms());
        let (lib, _) = jam_library::LibraryService::open(Some(dir.join("lib/library.json")));
        let lib = Arc::new(lib);
        win.set_library(lib.clone());
        let url = "http://127.0.0.1:9/folge.mp3";
        let mut sub = jam_net::podcast::Subscription::new("http://127.0.0.1:9/feed.xml");
        sub.episodes.push(jam_net::podcast::Episode {
            guid: "f1".into(),
            url: url.into(),
            ..Default::default()
        });
        win.pc.lib = Some(jam_net::podcast::Library {
            subs: vec![sub],
            ..Default::default()
        });
        win.pc_refresh_progress();
        let file = dir.join("lieder/1.wav");
        {
            let s = win.session().unwrap();
            let id = s.playlists.create("Gemischt");
            s.playlists
                .get_mut(id)
                .unwrap()
                .add([
                    jam_playlist::Entry::file(file.clone()),
                    jam_playlist::Entry::url(url),
                ])
                .unwrap();
            s.playlists.set_active(id).unwrap();
        }
        win.update();
        assert_eq!(win.state().playlist.len(), 2);
        assert!(!win.state().playlist[0].no_rating);
        assert!(win.state().playlist[1].no_rating, "Folge ohne Bewertung");
        // nur die Datei zeigt ihre fünf (leeren) Sterne
        let unset = testskin::px(3, 3, 3);
        let main = win.render((120, 250)).unwrap();
        let marks = count(&main, unset) + count(&main, testskin::PL_MARK_SET);
        assert_eq!(marks, 5 * 9 * 14, "eine Zeile mit Sternen");
        // Bewerten: die Folge nicht, die Datei schon
        win.commands
            .push(super::super::Command::RateEntries(vec![0, 1], 3));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        assert_eq!(lib.rating(&file), Some(3));
        assert_eq!(lib.rating(Path::new(url)), None);
        // Kontextmenü: Folge ohne „Bewertung“, Datei mit
        let has_rating = |w: &mut FormWindow, k: usize| {
            w.list_form_mut().key_playlist_select(&[k]);
            w.playlist_menu().iter().any(|m| m.id == "rating")
        };
        assert!(!has_rating(&mut win, 1));
        assert!(has_rating(&mut win, 0));
        // Schnellinfo der Folge: keine Bewertung verfügbar
        win.forms.hover.shown = Some((1, (0, 0)));
        win.update();
        assert_eq!(
            win.form
                .pin_value("prvQFI", "MarkAvailable")
                .map(|v| v.as_int()),
            Some(0)
        );
        win.forms.hover.shown = Some((0, (0, 0)));
        win.update();
        assert_eq!(
            win.form
                .pin_value("prvQFI", "MarkAvailable")
                .map(|v| v.as_int()),
            Some(1)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R2c (BUG-055 Nachtrag): Ein Titel aus „Default“ (rotes Cover) läuft, angezeigt wird die
    /// Playlist „Radio“ mit einem Sender und einer Podcast-Folge (Adresse) sowie einer Datei
    /// ohne Cover. Überfahren zeigt je den Eintrag (Name) und nie das laufende Cover, sondern
    /// den Platzhalter (Logo bzw. Podcast-Bild sind nicht im Bildspeicher) – auch mit einem
    /// Skin, dessen Schnellinfo an `prvPlayingFileInfo` gebunden ist.
    #[test]
    fn quick_info_in_other_playlist_never_shows_playing_cover() {
        for (tag, skin) in [
            ("r2c-a", testskin::acs5_forms()),
            ("r2c-b", testskin::acs5_forms_qfi_playing()),
        ] {
            let red = testskin::px(220, 0, 0);
            let (mut win, dir) = window(tag, &skin);
            std::fs::write(dir.join("lieder/cover.png"), png(40, 40, red)).unwrap();
            std::fs::create_dir_all(dir.join("ohne")).unwrap();
            wav(&dir.join("ohne/7.wav"), 8000, 5, "Sieben");
            win.set_cover_dir(Some(dir.join("covers")));
            play(&mut win);
            win.session().unwrap().pause();
            win.update();
            assert!(
                win.state().cover.is_some(),
                "laufendes Cover vorhanden ({tag})"
            );
            // Abo mit der Folge (Bilder nicht im Bildspeicher, kein Netz)
            let mut sub = jam_net::podcast::Subscription::new("http://127.0.0.1:9/feed.xml");
            sub.image = "http://127.0.0.1:9/podcast.png".into();
            sub.episodes.push(jam_net::podcast::Episode {
                guid: "f1".into(),
                url: "http://127.0.0.1:9/folge.mp3".into(),
                image: "http://127.0.0.1:9/folge.png".into(),
                ..Default::default()
            });
            win.pc.lib = Some(jam_net::podcast::Library {
                subs: vec![sub],
                ..Default::default()
            });
            // zweite Playlist mit Sender, Podcast-Folge und Datei ohne Cover, angezeigt
            {
                let s = win.session().unwrap();
                let id = s.playlists.create("Radio");
                s.playlists
                    .get_mut(id)
                    .unwrap()
                    .add([
                        jam_playlist::Entry {
                            title: Some("Sender".into()),
                            ..jam_playlist::Entry::url("http://127.0.0.1:9/stream")
                        },
                        jam_playlist::Entry {
                            title: Some("Folge".into()),
                            album: Some("Ein Podcast".into()),
                            ..jam_playlist::Entry::url("http://127.0.0.1:9/folge.mp3")
                        },
                        jam_playlist::Entry::file(dir.join("ohne/7.wav")),
                    ])
                    .unwrap();
                s.playlists.set_active(id).unwrap();
            }
            win.update();
            assert_eq!(win.state().playlist.len(), 3, "{tag}");
            assert_eq!(win.state().playlist_current, None, "{tag}");
            win.render((120, 250));
            let (cx, cy, cw, ch) = testskin::QFI_COVER;
            for k in 0..3 {
                win.pointer(PointerEvent::Left);
                win.forms.hover = Hover::default();
                let y = y_of(&win, k);
                win.pointer(PointerEvent::Moved(50, y));
                dwell(&mut win);
                win.update();
                let qfi = win.state().qfi.clone().expect("Schnellinfo");
                assert_eq!(qfi.index, k + 1, "{tag}");
                assert!(win.state().qfi_cover.is_none(), "{tag} Eintrag {k}");
                let size = spec(&mut win, QFI_KEY).expect("Schnellinfo").size;
                let s = win.render_extra(QFI_KEY, size).unwrap();
                assert_eq!(
                    s.pixel(cx + cw / 2, cy + ch / 2),
                    Some(testskin::COVER_PLACEHOLDER),
                    "{tag} Eintrag {k}"
                );
                let names = texts(&mut win, QFI_KEY);
                assert!(
                    !names.contains(&"1.wav".to_owned()),
                    "{tag} Eintrag {k}: {names:?}"
                );
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// R1 (`acPlayableFileShowFileInfoAtCursor`): Schnellinfo der laufenden Datei an der
    /// letzten Maus; Bewegen außerhalb der Einträge schließt sie nicht, eine Taste schon;
    /// ohne Titel nichts. R2: Menüs `pmNewPlaylist`, `pmPlaylistTabs`, `pmTray`,
    /// `CopyToClipboardContextMenu` und das eines `CustomContextMenu` haben Einträge;
    /// `TrayControl.MinimizedToTray` minimiert ohne Infobereich.
    #[test]
    fn quick_info_of_playing_file_and_r2_menus() {
        let (mut win, dir) = window("r1c", &testskin::acs5_r2());
        let run = |w: &mut FormWindow, a: &str| {
            w.commands.push(super::super::Command::Action(a.to_owned()));
            let mut r = Reaction::default();
            w.run_commands(&mut r);
            r
        };
        // ohne Titel: nichts
        run(&mut win, "acPlayableFileShowFileInfoAtCursor");
        assert!(spec(&mut win, QFI_KEY).is_none());
        play(&mut win);
        win.session().unwrap().pause();
        win.update();
        // Maus über dem Kopf (kein Eintrag), dann der Befehl
        win.pointer(PointerEvent::Moved(5, 40));
        run(&mut win, "acPlayableFileShowFileInfoAtCursor");
        let s = spec(&mut win, QFI_KEY).expect("Schnellinfo der laufenden Datei");
        assert_eq!(
            s.pos,
            Some((100 + 5 + QFI_OFFSET.0, 100 + 40 + QFI_OFFSET.1))
        );
        let playing = win.state().track.as_ref().unwrap().path.clone();
        assert_eq!(
            win.state().qfi.as_ref().map(|t| t.path.clone()),
            Some(playing)
        );
        assert!(texts(&mut win, QFI_KEY).contains(&"1.wav".to_owned()));
        // Bewegen (auch über Einträge) lässt sie offen
        win.pointer(PointerEvent::Moved(8, 42));
        let y = y_of(&win, 2);
        win.pointer(PointerEvent::Moved(50, y));
        win.qfi_tick_at(Instant::now() + Duration::from_secs(2));
        assert!(spec(&mut win, QFI_KEY).is_some());
        assert_eq!(win.state().qfi.as_ref().map(|t| t.index), Some(1));
        win.key(jam_render::window::Key::Down);
        assert!(spec(&mut win, QFI_KEY).is_none());
        assert!(!win.forms.hover.playing);
        // R2: eigene Menüinhalte
        for m in [
            "pmNewPlaylist",
            "pmPlaylistTabs",
            "pmTray",
            "CopyToClipboardContextMenu",
            "CustomContextMenu",
        ] {
            let items = win.extra_menu_items(m).unwrap_or_else(|| panic!("{m}"));
            assert!(items.iter().any(|i| i.enabled), "{m}");
        }
        assert!(win
            .extra_menu_items("pmNewPlaylist")
            .unwrap()
            .iter()
            .any(|i| i.id == "plm.new"));
        // R2: ohne Infobereich minimieren
        let r = run(&mut win, "TrayControl.MinimizedToTray");
        assert!(r.minimize);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bis `cond` gilt die Fenster weiterlaufen lassen (höchstens 5 s).
    fn wait_for(w: &mut FormWindow, what: &str, mut cond: impl FnMut(&mut FormWindow) -> bool) {
        let start = Instant::now();
        while !cond(w) {
            assert!(start.elapsed() < Duration::from_secs(5), "{what}");
            std::thread::sleep(Duration::from_millis(10));
            w.tick();
        }
    }

    /// X5 (Antwort 230): `.lrc` neben der Datei; die aktuelle Zeile folgt der Position der
    /// Engine (auch nach dem Spulen) in der Schriftfarbe des laufenden Playlist-Eintrags und
    /// scrollt mit; eigenes Blättern hält das Mitscrollen an; Klick auf eine Zeile springt zu
    /// ihrer Zeit.
    #[test]
    fn infobox_synced_lyrics() {
        use jam_skin_engine::LineMark;

        let (mut win, dir) = window("lrcsync", &testskin::acs5_forms());
        // erster Titel 30 s lang, mit `.lrc`
        wav(&dir.join("lieder/1.wav"), 8000, 300, "Eins");
        std::fs::write(
            dir.join("lieder/1.lrc"),
            "[ti:Eins]\n[00:00.00]Anfang\n[00:10.00]Mitte\n[00:20.00]Spaet\n[00:25.00]Ende\n",
        )
        .unwrap();
        win.run_menu_command("infobox");
        play(&mut win);
        win.update();
        assert_eq!(
            win.state().lyrics.as_deref(),
            Some("Anfang\nMitte\nSpaet\nEnde")
        );
        let node = win.infobox_lyrics_node().expect("Liedtext in der Infobox");
        let size = spec(&mut win, INFOBOX_KEY).unwrap().size;
        win.render_extra(INFOBOX_KEY, size).unwrap();
        let [b, g, r, _] = testskin::PL_PLAYING_FONT;
        let color = 0xFF00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
        let mark = |w: &FormWindow| w.pane_form(INFOBOX_KEY).unwrap().line_mark(node);
        assert_eq!(
            mark(&win),
            Some(LineMark {
                line: 0,
                color: Some(color)
            })
        );
        // Spulen auf 12 s: „Mitte“
        win.session().unwrap().seek(Duration::from_secs(12));
        wait_for(&mut win, "Zeile 1 nach dem Spulen", |w| {
            mark(w).map(|m| m.line) == Some(1)
        });
        // Mitscrollen: Zeile 1 ganz in der (eine Zeile hohen) Ansicht
        let view_state = |w: &mut FormWindow| {
            w.render_extra(INFOBOX_KEY, size).unwrap();
            let f = w.pane_form(INFOBOX_KEY).unwrap();
            let (view, top, lh) = f.text_line_in_view(node, 1).unwrap();
            let goal =
                crate::lyricsync::target(top, lh, f.nodes()[view].rect.h, f.scroll_view_max(view));
            (view, goal, lh, f.scroll_view_offset(view))
        };
        wait_for(&mut win, "Mitscrollen", |w| {
            let (_, goal, _, off) = view_state(w);
            off == goal && goal > 0
        });
        let (view, top, lh, _) = view_state(&mut win);
        let vr = win.pane_form(INFOBOX_KEY).unwrap().nodes()[view].rect;
        let shot = win.render_extra(INFOBOX_KEY, size).unwrap();
        let want = Some([b, g, r, 255]);
        let lit = (vr.y..vr.bottom())
            .flat_map(|y| (vr.x..vr.right()).map(move |x| (x, y)))
            .filter(|&(x, y)| shot.pixel(x, y) == want)
            .count();
        assert!(lit > 0, "Zeile in der Farbe des laufenden Eintrags");
        // eigenes Blättern (Rad) hält das Mitscrollen an
        let (cx, cy) = (vr.x + 5, vr.y + vr.h / 2);
        win.forms_pointer(INFOBOX_KEY, PointerEvent::Wheel(cx, cy, 1.0));
        assert!(win.forms.lyrics_follow.paused(Instant::now()));
        let (_, _, _, off) = view_state(&mut win);
        assert_ne!(off, top);
        for _ in 0..5 {
            win.tick();
        }
        assert_eq!(
            view_state(&mut win).3,
            off,
            "kein Mitscrollen nach eigenem Blättern"
        );
        // Klick auf die sichtbare Zeile springt zu ihrer Zeit
        let line = off / lh;
        let (_, line_top, _) = win
            .pane_form(INFOBOX_KEY)
            .unwrap()
            .text_line_in_view(node, line as usize)
            .unwrap();
        let y = vr.y + line_top - off + lh / 2;
        let before = win.session().unwrap().position();
        win.forms_pointer(
            INFOBOX_KEY,
            PointerEvent::Pressed(cx, y, PointerButton::Left),
        );
        win.forms_pointer(
            INFOBOX_KEY,
            PointerEvent::Released(cx, y, PointerButton::Left),
        );
        assert!(!win.forms.lyrics_follow.paused(Instant::now()));
        let to = [0u64, 10_000, 20_000, 25_000][line as usize];
        wait_for(&mut win, "Sprung zur Zeile", |w| {
            let p = w.session().unwrap().position().as_millis() as u64;
            p >= to && p < to + 1_500 && p.abs_diff(before.as_millis() as u64) > 1_000
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
