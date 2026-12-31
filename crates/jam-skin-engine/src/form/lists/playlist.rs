//! Playlist mit Einträgen (`skin-list-controls.md` v0.14 §3.6, Testversion T4): Gruppenköpfe,
//! zweizeilige Einträge, Zustände, Fokusrahmen, Bildlauf. Bedienung (v0.15 §3.7, U2) in
//! `playlist_input.rs`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::{find_in, Op};
use crate::form::tabs::ellipsize_with;
use crate::form::Form;
use crate::playback::{PlaylistData, TrackData};
use crate::resources::{ColorRef, ResolvedTexture, TextureRef};
use crate::template::{self, TextValue};
use crate::text::{self, HAlign, TextStyle, VAlign};
use jam_render::Rect;
use jam_skin_format::image::SkinImage;
use jam_skin_format::xml::Element;

/// Spalte des Aufklappknopfs links (Antwort 137 a).
pub(super) const LEFT_BUTTON_COLUMN: i32 = 10;

/// Vorlage Zeile 1 (`[Playlist.Manager] FormatMainLine`, frisches Profil).
pub const FORMAT_MAIN_LINE: &str = "%IF(%Artist,%Artist - %Title,%Title)";
/// Vorlage Zeile 2 (`FormatSecondLine`).
pub const FORMAT_SECOND_LINE: &str = "%FileFormat :: %SampleRate, %BitRate, %FileSize";
/// Vorlage der Gruppierung (`GroupFormatLine`).
pub const GROUP_FORMAT_LINE: &str = "%FileDir";

/// Kürzungszeichen (`skin-text.md`: „…“).
const ELLIPSIS: &str = "\u{2026}";

/// Bedienzustand einer Playlist (§3.7): Auswahl und Fokus über Zeilen (Gruppenköpfe und
/// Einträge), Anker, zugeklappte Gruppen, Bildlauf. Gilt für einen Inhalt (Kennung `sig`);
/// ändert sich der Inhalt von außen, beginnt er neu wie nach dem Laden. Eigene Änderungen
/// (Entfernen, Umsortieren) legen den Zustand für den erwarteten neuen Inhalt vorab ab.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaylistUi {
    pub(super) sig: u64,
    /// Ausgewählte Einträge (Index in der Playlist).
    pub selected: Vec<bool>,
    /// Ausgewählte Gruppenköpfe (Index der Gruppe).
    pub selected_headers: Vec<bool>,
    /// Zeile mit dem Fokusrahmen; `None` nach Klick ins Leere.
    pub focus: Option<PlRowKind>,
    /// Anker für Umschalt+Klick/Umschalt+Pfeil.
    pub anchor: Option<PlRowKind>,
    /// Zugeklappte Gruppen (Index der Gruppe).
    pub collapsed: Vec<bool>,
    /// Bildlauf in Pixeln (0 = oben).
    pub scroll: i32,
}

impl PlaylistUi {
    /// Fokussierter Eintrag (nicht Gruppenkopf).
    pub fn focused_item(&self) -> Option<usize> {
        match self.focus {
            Some(PlRowKind::Item(k)) => Some(k),
            _ => None,
        }
    }

    /// Ist die Zeile ausgewählt?
    pub fn is_selected(&self, row: PlRowKind) -> bool {
        match row {
            PlRowKind::Item(k) => self.selected.get(k).copied().unwrap_or(false),
            PlRowKind::Header(g) => self.selected_headers.get(g).copied().unwrap_or(false),
        }
    }

    /// Ausgewählte Einträge in Reihenfolge.
    pub fn selected_items(&self) -> Vec<usize> {
        (0..self.selected.len())
            .filter(|&k| self.selected[k])
            .collect()
    }
}

/// Art einer Zeile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlRowKind {
    /// Gruppenkopf (Index der Gruppe)
    Header(usize),
    /// Eintrag (Index in der Playlist)
    Item(usize),
}

/// Eine Zeile der Playlist (absolute Lage, ohne Beschnitt).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlRow {
    /// Art
    pub kind: PlRowKind,
    /// Oberkante (absolut, nach Bildlauf)
    pub y: i32,
    /// Höhe
    pub h: i32,
}

/// Maße einer Playlist (§3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlMetrics {
    /// Höhe des Gruppenkopfs.
    pub header_h: i32,
    /// Höhe eines Eintrags.
    pub item_h: i32,
    /// Zeilenhöhen h1, h2 (Schrift) und Höhe der Textzeilen max(h1, Schalter), max(h2, Marke).
    pub h1: i32,
    /// h2
    pub h2: i32,
    /// max(h1, Schalter)
    pub line1_h: i32,
    /// max(h2, Bewertungsbild)
    pub line2_h: i32,
    /// x des Schalters (relativ)
    pub switch_x: i32,
    /// rechter Inhaltsrand R (relativ)
    pub right: i32,
}

/// Wert von [`GROUP_FORMAT_LINE`] (`%FileDir`) eines Eintrags; H3: direkt statt über die
/// Vorlage (je Eintrag eine Kopie der Titeldaten).
fn group_key(t: &TrackData) -> String {
    t.dir()
}

/// Gruppenname: letzter Bestandteil des Ordners (§3.6 [UNBESTÄTIGT]).
fn group_name(t: &TrackData) -> String {
    let dir = group_key(t);
    dir.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// BUG-106 (Nachtrag): Gruppenname nach „Sortieren nach Album“: „Interpret – Album“; ohne
/// Album der Ordnername in Klammern („Interpret – (Ordner)“), ohne Interpret nur „(Ordner)“
/// bzw. „Album“. Interpret = Albuminterpret, sonst Interpret.
pub fn artist_album_name(t: &TrackData) -> String {
    fn some(v: &Option<String>) -> Option<&str> {
        v.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
    let artist = some(&t.album_artist).or_else(|| some(&t.artist));
    let album = some(&t.album)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("({})", group_name(t)));
    match artist {
        Some(a) => format!("{a} – {album}"),
        None => album,
    }
}

/// Gruppen aus aufeinanderfolgenden Einträgen mit gleichem `GroupFormatLine`-Wert
/// [UNBESTÄTIGT, Rückfrage 132]: (Name, Einträge). Radio-Einträge (Y2) bilden statt eines
/// Ordners die Gruppe [`crate::playback::RADIO_GROUP`] (übersetzt: `PlaylistData::radio_group`).
pub fn playlist_groups(data: &PlaylistData) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    let mut last_key: Option<String> = None;
    for (k, t) in data.entries.iter().enumerate() {
        // BUG-106 (Nachtrag): „Interpret – Album“ bzw. „Interpret – (Ordner)“, „(Ordner)“
        let album = if data.album_with_artist && !t.stream {
            Some(artist_album_name(t))
        } else {
            // Playlist „Podcasts“ (F6c): Gruppe = Album (Titel des Podcasts), auch für Adressen
            data.group_by_album
                .then(|| t.album.clone().filter(|a| !a.is_empty()))
                .flatten()
        };
        if let Some(a) = album {
            let key = format!("\0album\0{a}");
            if last_key.as_ref() != Some(&key) {
                out.push((a, Vec::new()));
                last_key = Some(key);
            }
            if let Some(g) = out.last_mut() {
                g.1.push(k);
            }
            continue;
        }
        let key = if t.stream {
            "\0radio".to_owned()
        } else {
            group_key(t)
        };
        if last_key.as_ref() != Some(&key) {
            let name = if t.stream {
                data.radio_group_name().to_owned()
            } else {
                group_name(t)
            };
            out.push((name, Vec::new()));
            last_key = Some(key);
        }
        if let Some(g) = out.last_mut() {
            g.1.push(k);
        }
    }
    out
}

/// Treffer der Schnellsuche (§3.8): `needle` (kleingeschrieben) ist Teilzeichenkette von
/// Titel, Interpret, Album oder Dateiname, ohne Groß-/Kleinschreibung; leer passt alles.
pub fn search_matches(t: &TrackData, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let file = t
        .path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let hit = [
        t.title.as_deref(),
        t.artist.as_deref(),
        t.album.as_deref(),
        Some(file.as_str()),
    ]
    .into_iter()
    .flatten()
    .any(|s| s.to_lowercase().contains(needle));
    hit
}

/// Gruppen einer Playlist: (Name, Einträge).
pub type Groups = Vec<(String, Vec<usize>)>;

/// Zeilen vor dem Bildlauf und Inhaltshöhe, geteilt.
type SharedRows = Arc<(Vec<PlRow>, i32)>;

/// H3: Zwischenspeicher der Playlist-Liste je Inhalt (geteilte Einträge, `Tracks::same`):
/// Kennung, Gruppen und Zeilen (vor dem Bildlauf) werden nur bei geändertem Inhalt bzw.
/// geänderter Ansicht neu berechnet – vorher mehrfach je Bild und Tastendruck.
#[derive(Debug, Clone, Default)]
pub(in crate::form) struct PlCache {
    entries: crate::playback::Tracks,
    by_album: bool,
    with_artist: bool,
    radio: String,
    sig: u64,
    groups: Arc<Groups>,
    rows: Option<(RowsKey, SharedRows)>,
}

#[derive(Debug, Clone, PartialEq)]
struct RowsKey {
    node: usize,
    needle: String,
    collapsed: Vec<bool>,
    header_h: i32,
    item_h: i32,
    top: i32,
}

impl PlCache {
    fn valid(&self, data: &PlaylistData) -> bool {
        self.entries.same(&data.entries)
            && self.by_album == data.group_by_album
            && self.with_artist == data.album_with_artist
            && self.radio == data.radio_group_name()
    }

    fn of(data: &PlaylistData) -> PlCache {
        PlCache {
            entries: data.entries.clone(),
            by_album: data.group_by_album,
            with_artist: data.album_with_artist,
            radio: data.radio_group_name().to_owned(),
            sig: signature(data),
            groups: Arc::new(playlist_groups(data)),
            rows: None,
        }
    }
}

pub(super) fn signature(data: &PlaylistData) -> u64 {
    let mut h = DefaultHasher::new();
    for t in &data.entries {
        t.path.hash(&mut h);
    }
    data.entries.len().hash(&mut h);
    h.finish()
}

/// Zustandsnamen für `ItemBackgroundColors`/`ItemLine…Fonts`, vom genauesten zum
/// allgemeinsten (§3.6; Rückgriff [UNBESTÄTIGT, Rückfrage 132]).
pub fn state_names(playing: bool, selected: bool, focused: bool, odd: bool) -> Vec<String> {
    let base = if playing { "Playing" } else { "" };
    let mut out: Vec<String> = Vec::new();
    for (s, f) in [(true, true), (true, false), (false, true), (false, false)] {
        if (s && !selected) || (f && !focused) {
            continue;
        }
        let name = format!(
            "{base}{}{}",
            if s { "Selected" } else { "" },
            if f { "Focused" } else { "" }
        );
        if name.is_empty() {
            if odd {
                out.push("Normal2".into());
            }
            out.push("Normal".into());
        } else {
            out.push(name);
        }
    }
    if !out.iter().any(|n| n == "Normal") {
        out.push("Normal".into());
    }
    out.dedup();
    out
}

impl Form {
    /// Zwischenspeicher zu `data` (neu, wenn sich der Inhalt geändert hat).
    fn pl_cache<R>(&self, data: &PlaylistData, f: impl FnOnce(&mut PlCache) -> R) -> R {
        let mut c = self.pl_cache.borrow_mut();
        if !c.valid(data) {
            *c = PlCache::of(data);
        }
        f(&mut c)
    }

    /// Kennung des Inhalts (Pfade), zwischengespeichert.
    pub(super) fn pl_signature(&self, data: &PlaylistData) -> u64 {
        self.pl_cache(data, |c| c.sig)
    }

    /// Gruppen ([`playlist_groups`]), zwischengespeichert.
    pub(super) fn pl_groups(&self, data: &PlaylistData) -> Arc<Groups> {
        self.pl_cache(data, |c| c.groups.clone())
    }

    /// Eigenschaft der Playlist: unter `Resources`, sonst wie bei den anderen Listen.
    fn pl_prop(&self, i: usize, name: &str) -> Option<&Element> {
        self.resources_prop(i, name).or_else(|| self.lprop(i, name))
    }

    /// Bild einer Playlist-Eigenschaft mit Größe von Einzelbild 0; leere Bilder → `None`.
    pub(super) fn pl_img(
        &self,
        i: usize,
        name: &str,
    ) -> Option<(ResolvedTexture, &SkinImage, i32, i32)> {
        let t = TextureRef::parse(self.pl_prop(i, name)?);
        if !t.is_set() {
            return None;
        }
        let t = self.resources.resolve_texture(&t)?;
        let img = self.image_named(&t.image)?;
        let f = img.frame_rect(0)?;
        (f.width > 0 && f.height > 0).then_some((t, img, f.width as i32, f.height as i32))
    }

    fn pl_size(&self, i: usize, name: &str) -> Option<(i32, i32)> {
        self.pl_img(i, name).map(|(_, _, w, h)| (w, h))
    }

    /// Schrift `group` (z. B. `ItemLine1Fonts`) im ersten vorhandenen Zustand aus `states`.
    fn pl_style(&self, i: usize, group: &str, states: &[String], h: HAlign) -> TextStyle {
        let el = self.pl_prop(i, group).and_then(|g| {
            states
                .iter()
                .find_map(|s| find_in(&g.children, s))
                .or_else(|| find_in(&g.children, "Normal"))
        });
        let f = el
            .map(|e| self.resources.resolve_list_font(e))
            .unwrap_or_default();
        self.make_style(&f, h, VAlign::Center)
    }

    /// Einfügelinie (2 px in der Schriftfarbe der Einträge) und Anzahl der gezogenen Einträge
    /// neben der Maus (Fläche `SelectionColor`-Vorgabe, weiße Schrift) beim Ziehen (F6a,
    /// BUG-031) [UNBESTÄTIGT, Rückfrage 412].
    pub(in crate::form) fn render_playlist_drag(
        &self,
        i: usize,
        s: &mut jam_render::Surface,
        clip: &Rect,
    ) {
        let Some(d) = self.pl_drag.filter(|d| d.node == i) else {
            return;
        };
        let r = self.nodes[i].rect;
        let st = self.pl_style(i, "ItemLine1Fonts", &[], HAlign::Center);
        if let Some(t) = d.target {
            let (rows, _) = self.playlist_rows(i);
            let items: Vec<(usize, &PlRow)> = rows
                .iter()
                .filter_map(|row| match row.kind {
                    PlRowKind::Item(k) => Some((k, row)),
                    PlRowKind::Header(_) => None,
                })
                .collect();
            let y = items
                .iter()
                .find(|(k, _)| *k >= t)
                .map(|(_, row)| row.y)
                .or_else(|| items.last().map(|(_, row)| row.y + row.h));
            if let Some(y) = y {
                let color = if st.color >> 24 == 0 {
                    0xFF30_96FA
                } else {
                    st.color | 0xFF00_0000
                };
                s.fill_rect(
                    Rect::new(r.x, y - 1, r.w, 2),
                    jam_render::Pargb::from_argb(color),
                    &clip.intersect(&r),
                );
            }
        }
        if d.count > 0 {
            let txt = d.count.to_string();
            let mut st = st;
            st.color = 0xFFFF_FFFF;
            st.shadow = None;
            let w = text::measure(&self.fonts, &st, &txt).unwrap_or(8) + 10;
            let h = (st.height.abs() + 6).max(14);
            let b = Rect::new(d.at.0 + 12, d.at.1 + 12, w.max(h), h);
            let c = clip.intersect(&s.bounds());
            s.fill_rect(b, jam_render::Pargb::from_argb(0xFF30_96FA), &c);
            if !self.text_enabled {
                return;
            }
            if let Some(l) =
                text::layout_text_in(&self.fonts, &st, &txt, b, c.intersect(&b), s.bounds())
            {
                text::draw_mask(s, &l.mask, l.color, &c.intersect(&b));
            }
        }
    }

    /// BUG-119 (`skin-library.md` §3e): Hinweis „No results matching search query“
    /// (übersetzbar) mittig oben in der Playlist, wenn die Schnellsuche nichts findet (Schrift
    /// der Einträge).
    pub fn playlist_no_results(&self, i: usize) -> bool {
        !self.quick_search().text.is_empty()
            && self
                .pin_source
                .playlist()
                .is_some_and(|d| !d.entries.is_empty())
            && self.playlist_rows(i).0.is_empty()
    }

    /// Erste Playlist dieses bzw. eines eingebetteten Formulars: (gezeigte Einträge, Hinweis
    /// „No results“ sichtbar); `None` ohne Playlist (BUG-119, für Prüfungen).
    pub fn first_playlist_shown(&self) -> Option<(usize, bool)> {
        if let Some(i) = (0..self.nodes.len()).find(|&i| self.is_playlist(i)) {
            let items = self
                .playlist_rows(i)
                .0
                .iter()
                .filter(|r| matches!(r.kind, PlRowKind::Item(_)))
                .count();
            return Some((items, self.playlist_no_results(i)));
        }
        self.docked
            .iter()
            .find_map(|d| d.form.first_playlist_shown())
    }

    pub(in crate::form) fn render_playlist_no_results(
        &self,
        i: usize,
        s: &mut jam_render::Surface,
        clip: &Rect,
    ) {
        if !self.text_enabled || !self.playlist_no_results(i) {
            return;
        }
        let r = self.nodes[i].rect;
        let st = self.pl_style(i, "ItemLine1Fonts", &[], HAlign::Center);
        let h = self.line_h(&st).max(1) + 6;
        let b = Rect::new(r.x, r.y + 4, r.w, h);
        let txt = crate::uitext::ui_texts().no_results.clone();
        let c = clip.intersect(&r);
        if let Some(l) = text::layout_text_in(&self.fonts, &st, &txt, b, c.intersect(&b), c) {
            text::draw_mask(s, &l.mask, l.color, &c);
        }
    }

    /// Schriftfarbe des laufenden Eintrags (`ItemLine1Fonts`, Zustand `Playing`) der ersten
    /// Playlist dieses Formulars bzw. seiner angedockten Formulare (z. B. `PlaylistFrame`),
    /// falls der Skin sie setzt (X5: aktuelle Liedtextzeile).
    pub fn playlist_playing_color(&self) -> Option<u32> {
        (0..self.nodes.len())
            .filter(|&k| self.is_playlist(k))
            .find_map(|k| {
                let g = self.pl_prop(k, "ItemLine1Fonts")?;
                let el = find_in(&g.children, "Playing")?;
                self.resources.resolve_list_font(el).color
            })
            .or_else(|| {
                self.docked
                    .iter()
                    .chain(&self.undocked)
                    .find_map(|d| d.form.playlist_playing_color())
            })
    }

    /// Farbe aus `ItemBackgroundColors` im ersten vorhandenen Zustand.
    fn pl_state_color(&self, i: usize, states: &[String]) -> Option<u32> {
        self.pl_group_color(i, "ItemBackgroundColors", states)
    }

    /// Farbe aus der Gruppe `group` (z. B. `HeaderBackgroundColors`) im ersten vorhandenen
    /// Zustand.
    fn pl_group_color(&self, i: usize, group: &str, states: &[String]) -> Option<u32> {
        let g = self.pl_prop(i, group)?;
        let el = states.iter().find_map(|s| find_in(&g.children, s))?;
        let c = ColorRef::parse_property(el, &mut Vec::new())?;
        self.resources.resolve_color(&c)
    }

    /// Ohne Fensterfokus (§3.7, Rückfrage 156): vor jedem Zustand mit `Selected` zuerst die
    /// Form mit `Inactive` statt `Focused` (`SelectedFocused` → `SelectedInactive`,
    /// `Selected` → `SelectedInactive`); `Focused` allein entfällt.
    pub(in crate::form) fn active_states(&self, states: Vec<String>) -> Vec<String> {
        inactive_states(states, self.list_active)
    }

    fn line_h(&self, style: &TextStyle) -> i32 {
        text::line_height(&self.fonts, style).unwrap_or(0)
    }

    /// Ist `i` die Liste `Playlist`?
    pub(in crate::form) fn is_playlist(&self, i: usize) -> bool {
        self.nodes[i]
            .link
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case("Playlist"))
    }

    /// Maße nach §3.6.
    pub fn playlist_metrics(&self, i: usize) -> PlMetrics {
        let normal = ["Normal".to_owned()];
        let hh = self.line_h(&self.pl_style(i, "HeaderFonts", &normal, HAlign::Left));
        let h1 = self.line_h(&self.pl_style(i, "ItemLine1Fonts", &normal, HAlign::Left));
        let h2 = self.line_h(&self.pl_style(i, "ItemLine2Fonts", &normal, HAlign::Left));
        let hsw = self.pl_size(i, "HeaderSwitches").map_or(0, |s| s.1);
        let sw = self.pl_size(i, "ItemSwitches").map_or(0, |s| s.1);
        let marks = self.pl_size(i, "ItemMarks").map_or(0, |s| s.1);
        let (bw, right_btn) = self.pl_button(i);
        let w = self.nodes[i].rect.w;
        let line1_h = h1.max(sw);
        let line2_h = h2.max(marks);
        PlMetrics {
            header_h: hh.max(hsw) + 13,
            item_h: line1_h + line2_h + 5,
            h1,
            h2,
            line1_h,
            line2_h,
            // Antwort 137 (a): Knopf links waagerecht mittig in einer Spalte der Breite 10 ab
            // x 6, Schalter direkt nach dem Knopf (Fantasy Knopf 8 bei 7 → Schalter 15, WMP8
            // Knopf 10 bei 6 → 16) [UNBESTÄTIGT]
            switch_x: 6 + if right_btn || bw == 0 {
                0
            } else {
                (LEFT_BUTTON_COLUMN - bw).max(0) / 2 + bw
            },
            right: w - 6 - if right_btn { bw } else { 0 },
        }
    }

    /// Breite des Aufklappknopfs und ob er rechts steht (`ebpRight`).
    pub(super) fn pl_button(&self, i: usize) -> (i32, bool) {
        let right = self
            .pl_prop(i, "HeaderExpandButtonPosition")
            .and_then(|p| p.get_attr("value"))
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("ebpRight"));
        let w = self.pl_size(i, "HeaderExpandButtons").map_or(0, |s| s.0);
        (w, right)
    }

    /// Bedienzustand (gespeichert oder wie nach dem Laden: aktueller Titel ausgewählt und
    /// fokussiert, oben).
    pub fn playlist_ui(&self, i: usize) -> PlaylistUi {
        let Some(data) = self.pin_source.playlist() else {
            return PlaylistUi::default();
        };
        let sig = self.pl_signature(data);
        if let Some(u) = self.playlist_ui.get(&i).filter(|u| u.sig == sig) {
            return u.clone();
        }
        let mut selected = vec![false; data.entries.len()];
        if let Some(c) = data.current.filter(|&c| c < selected.len()) {
            selected[c] = true;
        }
        let groups = self.pl_groups(data).len();
        let focus = data
            .current
            .filter(|&c| c < data.entries.len())
            .map(PlRowKind::Item);
        PlaylistUi {
            sig,
            selected,
            selected_headers: vec![false; groups],
            focus,
            anchor: focus,
            collapsed: vec![false; groups],
            scroll: 0,
        }
    }

    /// Zeilen in Reihenfolge (absolut, nach Bildlauf) und Inhaltshöhe. Einträge zugeklappter
    /// Gruppen fehlen (§3.7).
    pub fn playlist_rows(&self, i: usize) -> (Vec<PlRow>, i32) {
        let (mut rows, content) = self.playlist_rows_unscrolled(i);
        let r = self.nodes[i].rect;
        let scroll = self.playlist_ui(i).scroll.clamp(0, (content - r.h).max(0));
        for row in &mut rows {
            row.y -= scroll;
        }
        (rows, content)
    }

    /// Wirksamer Bildlauf (gespeicherter Wert, begrenzt auf den Inhalt, z. B. nach dem
    /// Entfernen von Einträgen).
    pub fn playlist_scroll_offset(&self, i: usize) -> i32 {
        let content = self.playlist_rows_shared(i).1;
        let h = self.nodes[i].rect.h;
        self.playlist_ui(i).scroll.clamp(0, (content - h).max(0))
    }

    fn playlist_rows_unscrolled(&self, i: usize) -> (Vec<PlRow>, i32) {
        let (rows, h) = &*self.playlist_rows_shared(i);
        (rows.clone(), *h)
    }

    /// Zeilen vor dem Bildlauf, geteilt (H3: zwischengespeichert je Inhalt und Ansicht).
    fn playlist_rows_shared(&self, i: usize) -> SharedRows {
        let Some(data) = self.pin_source.playlist() else {
            return Arc::default();
        };
        let m = self.playlist_metrics(i);
        let ui = self.playlist_ui(i);
        let r = self.nodes[i].rect;
        let key = RowsKey {
            node: i,
            needle: self.quick_search().needle(),
            collapsed: ui.collapsed,
            header_h: m.header_h,
            item_h: m.item_h,
            top: r.y,
        };
        self.pl_cache(data, |c| {
            if let Some((k, rows)) = &c.rows {
                if *k == key {
                    return rows.clone();
                }
            }
            let rows = Arc::new(build_rows(data, &c.groups, &key));
            c.rows = Some((key, rows.clone()));
            rows
        })
    }
}

/// Zeilen der Playlist vor dem Bildlauf und Inhaltshöhe (§3.7, §3.8).
fn build_rows(data: &PlaylistData, groups: &Groups, key: &RowsKey) -> (Vec<PlRow>, i32) {
    let RowsKey {
        needle,
        collapsed,
        header_h,
        item_h,
        top,
        ..
    } = key;
    let (header_h, item_h, top) = (*header_h, *item_h, *top);
    {
        let mut rows = Vec::with_capacity(data.entries.len() + groups.len());
        let mut y = 0;
        // Schnellsuche (§3.8): nur Treffer; Gruppen ohne Treffer fallen ganz weg, zugeklappte
        // Gruppen zeigen ihre Treffer [Vorschlag, Rückfrage 209]
        for (g, (_, entries)) in groups.iter().enumerate() {
            let entries: Vec<usize> = entries
                .iter()
                .copied()
                .filter(|&k| search_matches(&data.entries[k], needle))
                .collect();
            if !needle.is_empty() && entries.is_empty() {
                continue;
            }
            rows.push(PlRow {
                kind: PlRowKind::Header(g),
                y: top + y,
                h: header_h,
            });
            y += header_h;
            if needle.is_empty() && collapsed.get(g).copied().unwrap_or(false) {
                continue;
            }
            for k in entries {
                rows.push(PlRow {
                    kind: PlRowKind::Item(k),
                    y: top + y,
                    h: item_h,
                });
                y += item_h;
            }
        }
        (rows, y)
    }
}

impl Form {
    /// Bewertungsbild unter (`x`, `y`) (`ItemMarks`, W3): (Eintrag, Stern 1…5); `None`
    /// außerhalb der Bilder oder ohne `ItemMarks`.
    pub fn playlist_mark_at(&self, i: usize, x: i32, y: i32) -> Option<(usize, u8)> {
        let (_, _, w, h) = self.pl_img(i, "ItemMarks")?;
        let m = self.playlist_metrics(i);
        let r = self.nodes[i].rect;
        if !r.contains(x, y) {
            return None;
        }
        let (rows, _) = self.playlist_rows(i);
        let row = rows.iter().find(|row| y >= row.y && y < row.y + row.h)?;
        let PlRowKind::Item(k) = row.kind else {
            return None;
        };
        // S1 (W7): Podcast-Folgen haben keine Sterne
        if self
            .pin_source
            .playlist()
            .and_then(|d| d.entries.get(k))
            .is_some_and(|t| t.no_rating)
        {
            return None;
        }
        let my = row.y + 3 + m.line1_h + (m.line2_h - h) / 2;
        let mx = r.x + m.right - 5 * w;
        let inside = x >= mx && x < mx + 5 * w && y >= my && y < my + h;
        inside.then(|| (k, ((x - mx) / w + 1) as u8))
    }

    /// `Playlist.Viewport`: 1, wenn der Inhalt höher als die Liste ist (Bildlauf nötig), sonst
    /// 0 (`skin-data-providers.md` §10 v0.14) [UNBESTÄTIGT: Bedeutung bei Bildlauf].
    pub fn playlist_viewport(&self, i: usize) -> i64 {
        let content = self.playlist_rows_shared(i).1;
        i64::from(content > self.nodes[i].rect.h)
    }

    /// Schieber einer Bildlaufleiste für die Playlist `i` in einer Bahn der Länge `track`:
    /// (Anfang, Länge) oder `None`, wenn nichts zu blättern ist.
    pub fn playlist_thumb(&self, i: usize, track: i32, min_len: i32) -> Option<(i32, i32)> {
        let content = self.playlist_rows_shared(i).1;
        let view = self.nodes[i].rect.h;
        if content <= view || track <= 0 {
            return None;
        }
        let len = ((i64::from(track) * i64::from(view)) / i64::from(content)) as i32;
        let len = len.max(min_len).min(track);
        let scroll = self.playlist_scroll_offset(i);
        let pos = (i64::from(track - len) * i64::from(scroll) / i64::from(content - view)) as i32;
        Some((pos, len))
    }

    /// Zeichenschritte der Einträge (§3.6), nach dem Hintergrund (§3.5).
    pub(super) fn playlist_entry_ops(&self, i: usize, ops: &mut Vec<Op>) {
        let Some(data) = self.pin_source.playlist() else {
            return;
        };
        if data.entries.is_empty() {
            return;
        }
        let r = self.nodes[i].rect;
        let m = self.playlist_metrics(i);
        let ui = self.playlist_ui(i);
        let groups = self.pl_groups(data);
        // H3: nur die sichtbaren Zeilen (Suche über die sortierten Oberkanten)
        let shared = self.playlist_rows_shared(i);
        let scroll = ui.scroll.clamp(0, (shared.1 - r.h).max(0));
        let all = &shared.0;
        let first = all.partition_point(|row| row.y - scroll + row.h <= r.y);
        let (bw, right_btn) = self.pl_button(i);
        let x0 = r.x;
        let numw_text = format!("{}.", data.entries.len());
        for row in all[first..].iter().map(|row| PlRow {
            y: row.y - scroll,
            ..*row
        }) {
            if row.y >= r.bottom() {
                break;
            }
            if row.y + row.h <= r.y {
                continue;
            }
            match row.kind {
                PlRowKind::Header(g) => {
                    let (name, entries) = &groups[g];
                    let style = self.pl_style(i, "HeaderFonts", &["Normal".into()], HAlign::Left);
                    // Auswahl und Fokus (§3.7): Fläche ab x 4, y 4 bis über der Linie (Pandemic
                    // y 4…21 bei Höhe 25) [UNBESTÄTIGT als Regel]; Farbe aus
                    // `HeaderBackgroundColors` nur für ausgewählte Köpfe (Rückfrage 156)
                    let selected = ui.is_selected(row.kind);
                    let focused = ui.focus == Some(row.kind);
                    let harea = Rect::new(x0 + 4, row.y + 4, (r.w - 8).max(0), (row.h - 7).max(0));
                    // Hintergrund des Kopfs oder Linie in der Kopfschriftfarbe. Antwort 134
                    // (e 2): Kopf der Gruppe mit dem aktuellen Titel zeigt Einzelbild 1
                    // (WMP8: weiße Linie), andere Einzelbild 0 [UNBESTÄTIGT]
                    if let Some((t, ..)) = self.pl_img(i, "HeaderBackground") {
                        let current = data.current.is_some_and(|c| entries.contains(&c));
                        let frame = u32::from(current);
                        ops.push(Op::Image(t, frame, Rect::new(x0, row.y, r.w, row.h), r));
                    } else if r.w > 8 {
                        ops.push(Op::Fill(
                            Rect::new(x0 + 4, row.y + row.h - 2, r.w - 8, 1),
                            style.color,
                            r,
                        ));
                    }
                    if selected {
                        let states = self.active_states(state_names(false, true, focused, false));
                        if let Some(c) = self.pl_group_color(i, "HeaderBackgroundColors", &states) {
                            ops.push(Op::Fill(harea, c, r));
                        }
                    }
                    if focused && self.list_active {
                        if let Some(c) = self.pl_color_prop(i, "FocusRectColor") {
                            dotted_rect(ops, harea, c, r);
                        }
                    }
                    if let Some((t, _, w, h)) = self.pl_img(i, "HeaderExpandButtons") {
                        let bx = if right_btn {
                            r.w - 6 - w
                        } else {
                            6 + (LEFT_BUTTON_COLUMN - w).max(0) / 2
                        };
                        // Einzelbild 1 = aufgeklappt, 0 = zugeklappt (§3.7)
                        let frame = u32::from(!ui.collapsed.get(g).copied().unwrap_or(false));
                        ops.push(Op::Image(t, frame, Rect::new(x0 + bx, row.y + 7, w, h), r));
                    }
                    let mut tx = m.switch_x;
                    if let Some((t, _, w, h)) = self.pl_img(i, "HeaderSwitches") {
                        ops.push(Op::Image(
                            t,
                            1,
                            Rect::new(x0 + m.switch_x, row.y + 7, w, h),
                            r,
                        ));
                        tx += w;
                    }
                    // Antwort 134 (Pandemic: Name ab 25 bei Schalter 6…21): 3 px nach dem Schalter
                    tx += 3;
                    // Antwort 134 (b): Text senkrecht mittig im Kasten der Schalter (y 7, Höhe
                    // max(h, Schalter) = Kopfhöhe − 13) [UNBESTÄTIGT]
                    let bx = Rect::new(0, row.y + 7, 0, (row.h - 13).max(0));
                    // nicht verfügbare Einträge zählen mit, ohne Dauer (§3.9)
                    let total: u64 = entries
                        .iter()
                        .map(|&k| &data.entries[k])
                        .filter(|t| !t.missing)
                        .map(|t| t.duration_ms)
                        .sum();
                    let info = format!("{} / {}", entries.len(), template::short_duration(total));
                    // Angabe rechts, nur auf die Liste beschnitten (Antworten 132 (4), 134 (b),
                    // 137 (b)): letztes deckendes Pixel bei Knopf-x − 4 (Knopf rechts), sonst
                    // bei Breite − 14 [UNBESTÄTIGT]
                    let info_end = if right_btn && bw > 0 {
                        m.right - 4
                    } else {
                        r.w - 14
                    };
                    let info_x = self.push_text_ink_right(ops, &info, &style, x0 + info_end, bx, r);
                    let name_w = (info_x - x0 - 6 - tx).max(0);
                    let name = self.fit(&style, name, name_w);
                    self.push_text(
                        ops,
                        &name,
                        &style,
                        Rect::new(x0 + tx, bx.y, name_w, bx.h),
                        r,
                    );
                }
                PlRowKind::Item(k) => {
                    let t = &data.entries[k];
                    let playing = data.current == Some(k);
                    let selected = ui.selected.get(k).copied().unwrap_or(false);
                    let focused = ui.focus == Some(row.kind);
                    let odd = k % 2 == 1;
                    let states = self.active_states(state_names(playing, selected, focused, odd));
                    let area = Rect::new(x0 + 4, row.y, (r.w - 8).max(0), row.h);
                    if let Some(c) = self.pl_state_color(i, &states) {
                        ops.push(Op::Fill(area, c, r));
                    }
                    if focused && self.list_active {
                        if let Some(c) = self.pl_color_prop(i, "FocusRectColor") {
                            dotted_rect(ops, area, c, r);
                        }
                    }
                    let y1 = row.y + 3;
                    let y2 = y1 + m.line1_h;
                    // Antwort 132 (2): Text senkrecht mittig in der Zeile, 1 px höher als
                    // einfach abgerundet: ⌊(Zeilenhöhe − h − 1) / 2⌋ [UNBESTÄTIGT, Rückfrage 134]
                    let t1 = Rect::new(0, y1 + text_offset(m.line1_h, m.h1), 0, m.h1);
                    let t2 = Rect::new(0, y2 + text_offset(m.line2_h, m.h2), 0, m.h2);
                    let mut nx = m.switch_x;
                    if let Some((tex, _, w, h)) = self.pl_img(i, "ItemSwitches") {
                        let sy = y1 + (m.line1_h - h) / 2;
                        ops.push(Op::Image(tex, 1, Rect::new(x0 + m.switch_x, sy, w, h), r));
                        nx += w;
                    }
                    // Antwort 134 (a): Pandemic (Schalter 16 breit bei 6) Nummer ab 25,
                    // Text ab 40 → Spalte beginnt 1 px nach dem Schalter
                    nx += 1;
                    let mut s1 = self.pl_style(i, "ItemLine1Fonts", &states, HAlign::Left);
                    let mut s2 = self.pl_style(i, "ItemLine2Fonts", &states, HAlign::Left);
                    // nicht verfügbar (§3.9) bzw. deaktiviert (H5d): beide Zeilen gedämpft
                    if t.missing || t.disabled {
                        let c = self.missing_color(&s2);
                        s1.color = c;
                        s2.color = c;
                    }
                    // Antwort 132 (1): Nummernspalte ab nx, Breite = Vorschub von „N.“ der
                    // höchsten Nummer; Text 7 px danach; Nummer rechtsbündig (Vorschub) bis
                    // Text − 5 [UNBESTÄTIGT]
                    let num = format!("{}.", k + 1);
                    let col_w = self.advance(&s1, &numw_text);
                    let tx = nx + col_w + 7;
                    let num_x = tx - 5 - self.advance(&s1, &num);
                    let line = |x: i32, w: i32, t: Rect| Rect::new(x0 + x, t.y, w.max(0), t.h);
                    self.push_text(ops, &num, &s1, line(num_x, tx - num_x, t1), r);
                    // Antwort 132 (3): Dauer, letztes deckendes Pixel bei R − 7; nicht verfügbar:
                    // keine Dauer, Zeile 1 = Dateiname ohne Endung (§3.9)
                    let dur_x = if t.missing || t.stream {
                        x0 + m.right - 1
                    } else {
                        let dur = template::short_duration(t.duration_ms);
                        self.push_text_ink_right(ops, &dur, &s1, x0 + m.right - 7, t1, r)
                    };
                    let info = TextValue::FileInfo(Box::new(t.clone()));
                    let main_w = (dur_x - x0 - 6 - tx).max(0);
                    let main_text = if t.missing {
                        t.file_stem()
                    } else {
                        template::render(FORMAT_MAIN_LINE, &info)
                    };
                    let main = self.fit(&s1, &main_text, main_w);
                    self.push_text(ops, &main, &s1, line(tx, main_w, t1), r);
                    // Bewertungsbilder: fünf nebeneinander, das letzte endet bei R; Einzelbild 0 =
                    // keine Bewertung, 1 = gesetzter Stern (W3) [UNBESTÄTIGT: Einzelbild 1]
                    let mut marks_x = m.right;
                    if let Some((tex, img, w, h)) = self.pl_img(i, "ItemMarks") {
                        let my = y2 + (m.line2_h - h) / 2;
                        marks_x = m.right - 5 * w;
                        // S1 (W7): Podcast-Folge – Bereich bleibt leer
                        let stars_shown = if t.no_rating { 0 } else { 5 };
                        let set_frame = 1.min(img.frame_count().saturating_sub(1));
                        let stars = i32::from(t.rating.unwrap_or(0));
                        for j in 0..stars_shown {
                            ops.push(Op::Image(
                                tex.clone(),
                                if j < stars { set_frame } else { 0 },
                                Rect::new(x0 + marks_x + j * w, my, w, h),
                                r,
                            ));
                        }
                    }
                    let second_w = (marks_x - 6 - tx).max(0);
                    let second_text = if t.missing {
                        data.missing_line().to_owned()
                    } else if let Some(l) = &t.second_line {
                        l.clone()
                    } else {
                        template::render(FORMAT_SECOND_LINE, &info)
                    };
                    // R4: Hörstand der Podcast-Folge vor Zeile 2
                    let second_text = match &t.progress {
                        Some(p) if !t.missing => format!("{p} :: {second_text}"),
                        _ => second_text,
                    };
                    let second = self.fit(&s2, &second_text, second_w);
                    self.push_text(ops, &second, &s2, line(tx, second_w, t2), r);
                }
            }
        }
        let _ = bw;
    }

    /// Farbe nicht verfügbarer Einträge (§3.9): `FontDisabled` des Schemas (Gruppe `menu`),
    /// sonst die Farbe der Zeile 2 mit halber Deckkraft.
    fn missing_color(&self, line2: &TextStyle) -> u32 {
        self.scheme_disabled_color().unwrap_or_else(|| {
            let a = (line2.color >> 24) / 2;
            (a << 24) | (line2.color & 0x00FF_FFFF)
        })
    }

    fn pl_color_prop(&self, i: usize, name: &str) -> Option<u32> {
        let c = ColorRef::parse_property(self.pl_prop(i, name)?, &mut Vec::new())?;
        self.resources.resolve_color(&c)
    }

    /// Text auf `width` kürzen (mit „…“).
    fn fit(&self, style: &TextStyle, s: &str, width: i32) -> String {
        ellipsize_with(s, width, ELLIPSIS, &|t| {
            text::measure(&self.fonts, style, t)
        })
    }

    fn push_text(&self, ops: &mut Vec<Op>, s: &str, style: &TextStyle, rect: Rect, clip: Rect) {
        self.push_text_clipped(ops, s, style, rect, rect.intersect(&clip));
    }

    /// Text in `rect` gesetzt, beschnitten nur auf `clip`.
    fn push_text_clipped(
        &self,
        ops: &mut Vec<Op>,
        s: &str,
        style: &TextStyle,
        rect: Rect,
        clip: Rect,
    ) {
        if let Some(l) = text::layout_text_in(&self.fonts, style, s, rect, clip, clip) {
            ops.push(Op::Text(s.to_owned(), l, clip));
        }
    }

    /// Vorschub von `s` in Pixeln.
    fn advance(&self, style: &TextStyle, s: &str) -> i32 {
        let wide = Rect::new(0, 0, 10_000, 1_000);
        text::layout_text_in(&self.fonts, style, s, wide, wide, wide).map_or(0, |l| l.advance)
    }

    /// Text linksbündig so gesetzt, dass sein letztes deckendes Pixel in Spalte `last` liegt
    /// (Zeile `t`: y und Höhe). Liefert die erste Spalte des Satzes (Stift).
    fn push_text_ink_right(
        &self,
        ops: &mut Vec<Op>,
        s: &str,
        style: &TextStyle,
        last: i32,
        t: Rect,
        clip: Rect,
    ) -> i32 {
        let mut st = style.clone();
        st.halign = HAlign::Left;
        let wide = Rect::new(0, 0, 10_000, 1_000);
        let Some(probe) = text::layout_text_in(&self.fonts, &st, s, wide, wide, wide) else {
            return last;
        };
        let right = ink_right(&probe.mask).unwrap_or(probe.pen + probe.measure - 1);
        let x = last - (right - probe.pen);
        let rect = Rect::new(x, t.y, (last + 1 - x).max(probe.measure), t.h);
        self.push_text_clipped(ops, s, &st, rect, clip);
        x
    }

    /// Eintrag unter (`x`, `y`), falls dort einer liegt.
    pub fn playlist_entry_at(&self, i: usize, x: i32, y: i32) -> Option<usize> {
        let r = self.nodes[i].rect;
        if !r.contains(x, y) {
            return None;
        }
        self.playlist_rows(i)
            .0
            .into_iter()
            .find(|row| y >= row.y && y < row.y + row.h)
            .and_then(|row| match row.kind {
                PlRowKind::Item(k) => Some(k),
                PlRowKind::Header(_) => None,
            })
    }
}

/// Zustandsnamen ohne Fensterfokus (Rückfrage 156); `active` = unverändert.
pub fn inactive_states(states: Vec<String>, active: bool) -> Vec<String> {
    if active {
        return states;
    }
    let mut out: Vec<String> = Vec::new();
    for s in states {
        let base = s.replace("Focused", "");
        if base.contains("Selected") {
            out.push(format!("{base}Inactive"));
        }
        out.push(if base.is_empty() {
            "Normal".into()
        } else {
            base
        });
    }
    let mut seen: Vec<String> = Vec::new();
    out.retain(|s| {
        let new = !seen.contains(s);
        seen.push(s.clone());
        new
    });
    out
}

/// Senkrechter Versatz des Textes (Höhe `h`) in einer Zeile der Höhe `line_h`
/// (Antwort 132 (2), Messwerte Pandemic/Fantasy).
pub fn text_offset(line_h: i32, h: i32) -> i32 {
    (line_h - h - 1).div_euclid(2)
}

/// Letzte Spalte mit deckender Abdeckung (≥ 0,5) einer Maske.
fn ink_right(m: &text::Mask) -> Option<i32> {
    let w = m.rect.w.max(0) as usize;
    if w == 0 {
        return None;
    }
    (0..w)
        .rev()
        .find(|&x| m.cov.iter().skip(x).step_by(w).any(|&c| c >= 0.5))
        .map(|x| m.rect.x + x as i32)
}

/// Gepunkteter Rahmen (1 px, jedes zweite Pixel) um `r` (Fokusrahmen, §3.6).
fn dotted_rect(ops: &mut Vec<Op>, r: Rect, c: u32, clip: Rect) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let mut dot = |x: i32, y: i32| ops.push(Op::Fill(Rect::new(x, y, 1, 1), c, clip));
    for x in (r.x..r.right()).step_by(2) {
        dot(x, r.y);
        dot(x, r.bottom() - 1);
    }
    for y in (r.y..r.bottom()).step_by(2) {
        dot(r.x, y);
        dot(r.right() - 1, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Y2: Radio-Einträge bilden die Gruppe „Radio“ statt eines Ordners.
    #[test]
    fn radio_entries_form_own_group() {
        let file = |p: &str| TrackData {
            path: p.into(),
            ..TrackData::default()
        };
        let radio = |u: &str| TrackData {
            path: u.into(),
            stream: true,
            ..TrackData::default()
        };
        let data = PlaylistData {
            entries: vec![
                file("/musik/a/1.wav"),
                radio("http://127.0.0.1:1/x"),
                radio("http://127.0.0.1:2/y"),
                file("/musik/a/2.wav"),
            ]
            .into(),
            ..PlaylistData::default()
        };
        let g: Vec<(String, Vec<usize>)> = playlist_groups(&data);
        assert_eq!(g.len(), 3);
        assert_eq!(g[1], (crate::playback::RADIO_GROUP.to_owned(), vec![1, 2]));
        assert_eq!(g[0].0, "a");
        // übersetzter Name (Y6, Antwort 287)
        let data = PlaylistData {
            radio_group: "Rádio".into(),
            ..data
        };
        assert_eq!(playlist_groups(&data)[1].0, "Rádio");
    }

    /// Playlist „Podcasts“ (F6c): Gruppen nach Album, auch für Adressen; ohne Album wie sonst.
    #[test]
    fn groups_by_album() {
        let t = |path: &str, album: Option<&str>, stream: bool| TrackData {
            path: path.into(),
            album: album.map(str::to_owned),
            stream,
            ..TrackData::default()
        };
        let data = PlaylistData {
            entries: vec![
                t("http://x/1.mp3", Some("Pod A"), true),
                t("/p/a/2.mp3", Some("Pod A"), false),
                t("http://y/3.mp3", Some("Pod B"), true),
                t("http://z/radio", None, true),
            ]
            .into(),
            group_by_album: true,
            ..PlaylistData::default()
        };
        let g = playlist_groups(&data);
        let names: Vec<&str> = g.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Pod A", "Pod B", crate::playback::RADIO_GROUP]);
        assert_eq!(g[0].1, vec![0, 1]);
    }

    /// BUG-106 (Nachtrag): nach „Sortieren nach Album“ „Interpret – Album“; ohne Album
    /// „Interpret – (Ordner)“, ohne Interpret „(Ordner)“ bzw. das Album; Albuminterpret vor
    /// Interpret; gleiche Namen hintereinander bilden eine Gruppe.
    #[test]
    fn album_groups_with_artist() {
        let t =
            |path: &str, artist: Option<&str>, aa: Option<&str>, album: Option<&str>| TrackData {
                path: path.into(),
                artist: artist.map(str::to_owned),
                album_artist: aa.map(str::to_owned),
                album: album.map(str::to_owned),
                ..TrackData::default()
            };
        let data = PlaylistData {
            entries: vec![
                t("/m/a/1.mp3", Some("Band"), None, Some("Platte")),
                t("/m/a/2.mp3", Some("Band"), None, Some("Platte")),
                t("/m/b/3.mp3", Some("Gast"), Some("Band"), Some("Platte")),
                t("/m/lose/4.mp3", Some("Band"), None, None),
                t("/m/ohne/5.mp3", None, None, None),
                t("/m/c/6.mp3", None, None, Some("Nur Album")),
                t("/m/c/7.mp3", Some("  "), None, Some(" ")),
            ]
            .into(),
            group_by_album: true,
            album_with_artist: true,
            ..PlaylistData::default()
        };
        let g = playlist_groups(&data);
        let names: Vec<(&str, usize)> = g.iter().map(|(n, e)| (n.as_str(), e.len())).collect();
        assert_eq!(
            names,
            [
                ("Band – Platte", 3),
                ("Band – (lose)", 1),
                ("(ohne)", 1),
                ("Nur Album", 1),
                ("(c)", 1)
            ]
        );
    }

    #[test]
    fn state_fallbacks() {
        assert_eq!(
            state_names(true, true, true, false),
            [
                "PlayingSelectedFocused",
                "PlayingSelected",
                "PlayingFocused",
                "Playing",
                "Normal"
            ]
        );
        assert_eq!(
            state_names(false, false, false, true),
            ["Normal2", "Normal"]
        );
        assert_eq!(
            state_names(false, true, false, false),
            ["Selected", "Normal"]
        );
    }
}
