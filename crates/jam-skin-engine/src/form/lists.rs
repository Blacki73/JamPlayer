//! Verknüpfte Listen (`control link="…"`) im Ruhezustand (`skin-list-controls.md` v0.3 §3):
//! `MLTable` mit Vorgabe-Spalten, Kopf, Filterknöpfen und waagerechter Bildlaufleiste,
//! `MLGroupingTree` mit Alphabet-Index; die leere `Playlist` nur ihren Hintergrund aus
//! `Resources` (v0.5 §3.5); `DropWheel_*` zeichnet nichts.

use jam_render::{Pargb, Rect, Surface};
use jam_skin_format::image::SkinImage;
use jam_skin_format::xml::Element;

use super::{draw_skin_image, tabs::ellipsize, Form};

mod playlist;
mod playlist_input;
use crate::props;
use crate::resources::{ColorRef, ResolvedTexture, TextureRef};
use crate::text::{self, HAlign, TextLayout, TextStyle, VAlign};
pub(in crate::form) use playlist::PlCache;
pub use playlist::{
    inactive_states, playlist_groups, search_matches, state_names,
    text_offset as playlist_text_offset, PlMetrics, PlRow, PlRowKind, PlaylistUi, FORMAT_MAIN_LINE,
    FORMAT_SECOND_LINE, GROUP_FORMAT_LINE,
};
pub use playlist_input::{moved_order, ListKey, Modifiers, PlDrag, DRAG_THRESHOLD};

/// Vorgabe-Spalten der Tabelle (§3.2): Kopf, Breite, Filterknopf.
pub const ML_COLUMNS: [(&str, i32, bool); 12] = [
    ("#", 100, false),
    ("File Name", 100, false),
    ("Title", 100, true),
    ("Album", 100, true),
    ("Artist", 100, true),
    ("Genre", 100, true),
    ("Year", 100, true),
    ("Labels", 100, true),
    ("Duration", 100, false),
    ("Rating", 100, true),
    ("User Rating", 66, true),
    ("Last playback", 100, true),
];

/// Lage von Zeilenbereich und Zelle „*“ einer Bibliotheksliste (für Inhalt und Treffer, W2).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ListGeom {
    table: bool,
    /// Zeilenbereich
    rows: Rect,
    /// Zeilenhöhe und Abstand zweier Zeilen (mit Gitterlinie)
    rh: i32,
    pitch: i32,
    /// Zelle „*“ (Baum)
    cell: Rect,
    /// Zellen der Buchstaben nach „*“ (Baum, X6)
    letters: Vec<Rect>,
    /// ganze Liste
    rect: Rect,
    /// Inhaltsbreite und größter waagerechter Bildlauf (Tabelle)
    max_hscroll: i32,
    /// Linke Kante der ersten Spalte nach dem waagerechten Bildlauf (Tabelle, W4)
    cols_x: i32,
    /// Eingebaute Bildlaufleisten der Tabelle (F6b, BUG-040); `vbar` auch am Baum (BUG-087)
    hbar: Option<crate::library::LibraryBar>,
    vbar: Option<crate::library::LibraryBar>,
    /// N6: Kopfzeile (beschnitten) und je Spalte Kopf und Filterknopf (Tabelle)
    header: Rect,
    heads: Vec<(Rect, Option<Rect>)>,
}

/// Ein Zeichenschritt einer Liste; jeder mit eigenem Beschnitt.
#[derive(Debug, Clone)]
enum Op {
    Fill(Rect, u32, Rect),
    Image(ResolvedTexture, u32, Rect, Rect),
    Text(String, TextLayout, Rect),
}

fn find_in<'a>(list: &'a [Element], name: &str) -> Option<&'a Element> {
    list.iter().find(|p| {
        p.name == "property"
            && p.get_attr("name")
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

/// Grauwert der Zeile `k` der Index-Leiste ohne Texturen (§3.3 v0.6, beobachtet bei Höhe 27:
/// 0 → 255, 1–9 → 246, 10 → 243, 11–22 → 240, 23 → 232, 24 → 188, 25–26 → 255). Andere Höhen:
/// die letzten fünf Zeilen wie dort, davor 246/243/240 [UNBESTÄTIGT, Rückfrage 106].
pub(crate) fn index_gray(k: i32, ih: i32) -> u32 {
    match k {
        0 => 255,
        _ if k >= ih - 2 => 255,
        _ if k == ih - 3 => 188,
        _ if k == ih - 4 => 232,
        1..=9 => 246,
        10 => 243,
        _ => 240,
    }
}

/// Vier Abstände (links, oben, rechts, unten) einer Eigenschaft (§3.1 v0.6): Unterelemente
/// `Left`/`Top`/`Right`/`Bottom` mit `value`, `All` für Seiten ohne eigenen Eintrag, fehlende
/// Seiten 0; oder eine Wertliste `value="l,o,r,u"`.
pub(crate) fn offsets4(el: &Element) -> Option<[i32; 4]> {
    if let Some(v) = el.get_attr("value").filter(|v| !v.trim().is_empty()) {
        return props::parse_list::<4>(v);
    }
    let side = |n: &str| {
        find_in(&el.children, n)
            .and_then(|p| p.get_attr("value"))
            .and_then(props::parse_int)
    };
    let all = side("All");
    let any = all.is_some()
        || ["Left", "Top", "Right", "Bottom"]
            .iter()
            .any(|n| side(n).is_some());
    any.then(|| ["Left", "Top", "Right", "Bottom"].map(|n| side(n).or(all).unwrap_or(0)))
}

/// Abstände des Zelltexts ohne `RowContentOffsets` (links, oben, rechts, unten).
pub fn ml_default_offsets(table: bool) -> [i32; 4] {
    let k = if table {
        ML_TABLE_TEXT_INSET
    } else {
        ML_TREE_TEXT_INSET
    };
    [k, 0, k, 0]
}

fn shrink(r: Rect, k: i32) -> Rect {
    Rect::new(r.x + k, r.y + k, (r.w - 2 * k).max(0), (r.h - 2 * k).max(0))
}

/// Zuschlag zur Schrifthöhe für die Zeilenhöhe von Tabelle und Baum ohne
/// `RowContentOffsets` (`skin-list-controls.md` §3.10: bei Pandemic 21 px; Rückfrage 267).
pub const ML_ROW_EXTRA: i32 = 5;

/// Linker Textabstand in Tabellenzellen ohne `RowContentOffsets` (X7, Pandemic-Vergleich:
/// Text 4 px rechts vom Spaltenrand; Vorschlag, Rückfrage 271).
pub const ML_TABLE_TEXT_INSET: i32 = 4;
/// Linker Textabstand im Baum ohne `RowContentOffsets` (X7: 3 px; Rückfrage 271).
/// Rechts gilt ohne `RowContentOffsets` derselbe Abstand wie links (Y6, Antwort 271): die
/// Kürzung mit „…“ endet so weit vor dem Spalten- bzw. Zeilenrand wie der Text danach beginnt.
pub const ML_TREE_TEXT_INSET: i32 = 3;
/// Buchstabe im Alphabet-Index: linksbündig so weit hinter dem Beginn seiner Zelle (Y6,
/// Antwort 271: Pandemic ≈ 3 px), wenn die Zellentextur `AlphabeticIndexCell` keinen linken
/// Innenabstand B hat; sonst B links [Vorschlag, Rückfrage 329].
pub const ML_INDEX_LETTER_INSET: i32 = 3;

/// Breite der senkrechten Leiste der Tabelle ohne Texturen (F6b, BUG-040, Vorschlag).
const ML_VBAR_WIDTH: i32 = 10;
/// BUG-090: Griffbreite links und rechts einer Spaltengrenze im Kopf.
const ML_DIVIDER_GRIP: i32 = 3;
/// Mindestlänge ihres Schiebers.
const ML_VBAR_MIN_THUMB: i32 = 12;
/// Farben der Spur und des Schiebers ohne Texturen.
const ML_VBAR_TRACK: u32 = 0xFFD8_D8D8;
const ML_VBAR_THUMB: u32 = 0xFF8C_8C8C;

/// Textfläche eines Buchstabens im Alphabet-Index: Zelle ab `inset` (linksbündig zu setzen).
pub fn index_letter_rect(cell: Rect, inset: i32) -> Rect {
    Rect::new(cell.x + inset, cell.y, (cell.w - inset).max(0), cell.h)
}

/// Zeilenhöhe der Stilschrift für Tabelle und Baum der Bibliothek mit Inhalt: `|Height|` gilt
/// als Schriftgröße (wie negative Höhen, `skin-list-controls.md` §3.10: Tahoma 13 → 16 px).
pub fn ml_line_height(fonts: &text::FontDb, style: &TextStyle) -> i32 {
    let mut st = style.clone();
    st.height = -st.height.abs();
    text::line_height(fonts, &st).unwrap_or(0)
}

impl Form {
    /// Eigenschaft einer Liste: zuerst auf Elementebene, dann unter `Style`, dann unter
    /// `StyleScrollBox` (Lage im Katalog nicht beschrieben, Rückfrage 96).
    fn lprop(&self, i: usize, name: &str) -> Option<&Element> {
        let ps = &self.nodes[i].properties;
        find_in(ps, name).or_else(|| {
            ["Style", "StyleScrollBox"]
                .iter()
                .filter_map(|g| find_in(ps, g))
                .find_map(|g| find_in(&g.children, name))
        })
    }

    fn lvalue(&self, i: usize, name: &str) -> Option<&str> {
        self.lprop(i, name)?.get_attr("value")
    }

    fn lcolor(&self, i: usize, name: &str) -> Option<u32> {
        let c = ColorRef::parse_property(self.lprop(i, name)?, &mut Vec::new())?;
        self.resources.resolve_color(&c)
    }

    fn ltex(&self, i: usize, name: &str) -> Option<ResolvedTexture> {
        let t = TextureRef::parse(self.lprop(i, name)?);
        if !t.is_set() {
            return None;
        }
        self.resources.resolve_texture(&t)
    }

    fn limg(&self, i: usize, name: &str) -> Option<(ResolvedTexture, &SkinImage)> {
        let t = self.ltex(i, name)?;
        let img = self.image_named(&t.image)?;
        Some((t, img))
    }

    fn lstyle(&self, i: usize, name: &str, h: HAlign, v: VAlign) -> TextStyle {
        let f = self
            .lprop(i, name)
            .map(|e| self.resources.resolve_list_font(e))
            .unwrap_or_default();
        self.make_style(&f, h, v)
    }

    /// Eigenschaft `name` unter `Resources` (Playlist, §3.5).
    fn resources_prop(&self, i: usize, name: &str) -> Option<&Element> {
        let r = find_in(&self.nodes[i].properties, "Resources")?;
        find_in(&r.children, name)
    }

    /// Hintergrund der leeren Playlist (§3.5): `Resources.BackgroundColor`, dann
    /// `Resources.Background` (Einzelbild 0) über die ganze Fläche.
    fn playlist_ops(&self, i: usize) -> Vec<Op> {
        let r = self.nodes[i].rect;
        let mut ops = Vec::new();
        let color = self
            .resources_prop(i, "BackgroundColor")
            .and_then(|p| ColorRef::parse_property(p, &mut Vec::new()))
            .and_then(|c| self.resources.resolve_color(&c));
        if let Some(c) = color {
            ops.push(Op::Fill(r, c, r));
        }
        if let Some(t) = self.playlist_background(i) {
            ops.push(Op::Image(t, 0, r, r));
        }
        // Einträge (§3.6, T4)
        self.playlist_entry_ops(i, &mut ops);
        ops
    }

    fn playlist_background(&self, i: usize) -> Option<ResolvedTexture> {
        let t = TextureRef::parse(self.resources_prop(i, "Background")?);
        if !t.is_set() {
            return None;
        }
        self.resources.resolve_texture(&t)
    }

    /// Bilder einer Liste (zum Vorladen).
    pub(super) fn list_textures(&self, i: usize) -> Vec<ResolvedTexture> {
        if self.nodes[i].link.is_none() {
            return Vec::new();
        }
        if self.is_playlist(i) {
            let mut v: Vec<ResolvedTexture> = self.playlist_background(i).into_iter().collect();
            for p in [
                "HeaderSwitches",
                "HeaderExpandButtons",
                "HeaderBackground",
                "ItemSwitches",
                "ItemMarks",
            ] {
                let t = self
                    .resources_prop(i, p)
                    .or_else(|| self.lprop(i, p))
                    .map(TextureRef::parse)
                    .filter(TextureRef::is_set)
                    .and_then(|t| self.resources.resolve_texture(&t));
                v.extend(t);
            }
            return v;
        }
        // BUG-097: auch die senkrechten Leisten und der Sortierpfeil – sonst bleiben ihre Bilder
        // unentpackt (H3) und werden nicht gezeichnet
        [
            "ColumnHeader",
            "ColumnHeaderFilterButton",
            "ColumnHeaderSortingArrow",
            "TextureButtonsHorz",
            "TextureBackgroundHorz",
            "TextureThumbHorz",
            "TextureButtonsVert",
            "TextureBackgroundVert",
            "TextureThumbVert",
            "AlphabeticIndex",
            "AlphabeticIndexCell",
        ]
        .iter()
        .filter_map(|p| self.ltex(i, p))
        .collect()
    }

    /// Zeichenschritte der Liste `i` (leer für `DropWheel_*` und andere).
    fn list_ops(&self, i: usize) -> Vec<Op> {
        self.list_ops_geom(i).0
    }

    /// Zeichenschritte und Lage der Liste `i`.
    fn list_ops_geom(&self, i: usize) -> (Vec<Op>, Option<ListGeom>) {
        let n = &self.nodes[i];
        let Some(link) = n.link.as_deref() else {
            return (Vec::new(), None);
        };
        if link.eq_ignore_ascii_case("Playlist") {
            return (self.playlist_ops(i), None);
        }
        let table = link.eq_ignore_ascii_case("MLTable");
        if !table && !link.eq_ignore_ascii_case("MLGroupingTree") {
            return (Vec::new(), None);
        }
        let lib = self.pin_source.library();
        let r = n.rect;
        let mut ops = Vec::new();
        // Rahmen (§3.1): ohne `Borders` 1 Pixel `BorderColor`, darin 1 Pixel Hintergrund
        let framed = self.lprop(i, "Borders").is_none();
        let content = if framed { shrink(r, 2) } else { r };
        if framed {
            if let Some(c) = self.lcolor(i, "BorderColor") {
                for e in [
                    Rect::new(r.x, r.y, r.w, 1),
                    Rect::new(r.x, r.bottom() - 1, r.w, 1),
                    Rect::new(r.x, r.y + 1, 1, (r.h - 2).max(0)),
                    Rect::new(r.right() - 1, r.y + 1, 1, (r.h - 2).max(0)),
                ] {
                    ops.push(Op::Fill(e, c, r));
                }
            }
        }
        let parent_bg = self
            .lvalue(i, "ParentBackground")
            .and_then(props::parse_bool)
            .unwrap_or(false);
        if !parent_bg {
            if let Some(c) = self.lcolor(i, "BackgroundColor") {
                let bg = if framed { shrink(r, 1) } else { r };
                ops.push(Op::Fill(bg, c, r));
            }
        }
        // Gitter: fehlt → beide; "" → keine; sonst nach den genannten Richtungen
        let (hgrid, vgrid) = match self.lvalue(i, "GridLines") {
            None if self.lprop(i, "GridLines").is_none() => (true, true),
            v => {
                let v = v.unwrap_or_default().to_ascii_lowercase();
                (v.contains("horizontal"), v.contains("vertical"))
            }
        };
        let grid = self.lcolor(i, "GridColor");
        let row_style = self.lstyle(i, "Font", HAlign::Left, VAlign::Center);
        let h = text::line_height(&self.fonts, &row_style).unwrap_or(0);
        // Zeilenhöhe (§3.1): h + `RowContentOffsets` oben + unten. Ohne `RowContentOffsets`
        // und mit Inhalt (§3.10): Zeilenhöhe der Stilschrift mit |Height| als Schriftgröße
        // („Tahoma 13 → 16 px“) + 5, bei Pandemic 21; ohne Inhalt wie bisher h (Ruhezustand
        // unverändert). Rückfrage 267.
        let filled = lib.is_some_and(|l| !l.tree.is_empty() || !l.rows.is_empty());
        let rh = match self.lprop(i, "RowContentOffsets").and_then(offsets4) {
            Some([_, ot, _, ob]) => h + ot + ob,
            None if filled => ml_line_height(&self.fonts, &row_style) + ML_ROW_EXTRA,
            None => h,
        }
        .max(1);
        let mut rows_area;
        let mut cell_rect = Rect::new(0, 0, 0, 0);
        let mut letter_rects = Vec::new();
        let mut max_hs = 0;
        let mut cols_x = 0;
        let mut hbar = None;
        let mut vbar = None;
        let mut header = Rect::new(0, 0, 0, 0);
        let mut heads: Vec<(Rect, Option<Rect>)> = Vec::new();
        if table {
            // Kopfzeile (§3.2)
            let head = self.limg(i, "ColumnHeader");
            let b = head
                .as_ref()
                .and_then(|(_, im)| im.layout.map(|l| l.content_offsets))
                .unwrap_or_default();
            let hstyle = self.lstyle(i, "ColumnHeaderFont", HAlign::Left, VAlign::Center);
            let hh = text::line_height(&self.fonts, &hstyle).unwrap_or(0) + b.top + b.bottom;
            // waagerechte Bildlaufleiste
            let total: i32 = (0..ML_COLUMNS.len())
                .map(|c| crate::library::column_width(lib, c))
                .sum();
            // Höhe = größte Einzelbildhöhe der drei Texturen (v0.9); leere Knopftextur (0×0)
            // → Knöpfe 0 breit
            let frame = |name: &str| {
                self.limg(i, name).and_then(|(t, im)| {
                    let f = im.frame_rect(0)?;
                    Some((t, f.width as i32, f.height as i32))
                })
            };
            let buttons = frame("TextureButtonsHorz");
            let sbh = [
                buttons.as_ref().map(|b| b.2),
                frame("TextureBackgroundHorz").map(|b| b.2),
                frame("TextureThumbHorz").map(|b| b.2),
            ]
            .into_iter()
            .flatten()
            .max()
            .unwrap_or(0);
            let sb = (total > content.w && sbh > 0).then(|| {
                (
                    buttons.as_ref().map(|b| b.0.clone()),
                    buttons.as_ref().map_or(0, |b| b.1),
                    sbh,
                )
            });
            let sbh = sb.as_ref().map_or(0, |s| s.2);
            rows_area = Rect::new(
                content.x,
                content.y + hh,
                content.w,
                (content.h - hh - sbh).max(0),
            );
            // F6b (BUG-040): senkrechte Leiste rechts neben den Zeilen, wenn nicht alle Zeilen
            // passen und keine `ScrollBar` des Skins an die Tabelle gebunden ist [Vorschlag,
            // Rückfrage 419]
            let pitch0 = rh + i32::from(grid.is_some() && hgrid);
            let nrows = lib.map_or(0, |l| l.rows.len());
            let vis = if pitch0 > 0 {
                ((rows_area.h + pitch0 - rh) / pitch0).max(1) as usize
            } else {
                1
            };
            let vw = if nrows > vis && !self.has_skin_scrollbar(i) {
                [
                    frame("TextureButtonsVert").map(|b| b.1),
                    frame("TextureBackgroundVert").map(|b| b.1),
                    frame("TextureThumbVert").map(|b| b.1),
                ]
                .into_iter()
                .flatten()
                .max()
                .filter(|&w| w > 0)
                .unwrap_or(if sbh > 0 { sbh } else { ML_VBAR_WIDTH })
                .min(rows_area.w / 2)
            } else {
                0
            };
            rows_area.w -= vw;
            // waagerechter Bildlauf (W2): Spalten und Kopf um `hs` nach links
            max_hs = (total - rows_area.w).max(0);
            let hs = lib.map_or(0, |l| l.hscroll.clamp(0, max_hs));
            cols_x = content.x - hs;
            self.rows(&mut ops, i, rows_area, rh, grid.filter(|_| hgrid));
            if let Some(l) = lib {
                let pitch = rh + i32::from(grid.is_some() && hgrid);
                self.ml_table_rows(&mut ops, i, l, rows_area, rh, pitch, content.x - hs);
            }
            if vgrid {
                if let Some(g) = grid {
                    let mut x = content.x - hs;
                    for c in 0..ML_COLUMNS.len() {
                        x += crate::library::column_width(lib, c);
                        ops.push(Op::Fill(
                            Rect::new(x - 1, rows_area.y, 1, rows_area.h),
                            g,
                            rows_area,
                        ));
                    }
                }
            }
            if vw > 0 {
                let max = nrows.saturating_sub(vis) as i32;
                let pos = lib.map_or(0, |l| l.scroll as i32).clamp(0, max);
                vbar = Some(self.ml_vbar(
                    &mut ops,
                    i,
                    Rect::new(rows_area.right(), rows_area.y, vw, rows_area.h),
                    (pos, max, vis as i32, nrows as i32),
                ));
            }
            let hclip = Rect::new(content.x, content.y, content.w, hh).intersect(&content);
            let filter = self
                .limg(i, "ColumnHeaderFilterButton")
                .and_then(|(t, im)| {
                    let f = im.frame_rect(0)?;
                    Some((t, f.width as i32, f.height as i32))
                });
            // N6 (§3a): Sortierpfeil `ColumnHeaderSortingArrow` (Einzelbild 0 auf, 1 ab
            // [UNBESTÄTIGT, Rückfrage 534]); ohne Bild ein Dreieck in der Kopfschrift
            let arrow = self
                .limg(i, "ColumnHeaderSortingArrow")
                .and_then(|(t, im)| {
                    let f = im.frame_rect(0)?;
                    Some((t, f.width as i32, f.height as i32, im.frame_count()))
                });
            let (sort, filtered) = lib.map_or((None, Vec::new()), |l| (l.sort, l.filtered.clone()));
            header = hclip;
            let mut x = content.x - hs;
            // Köpfe in der Sprache der Oberfläche (Rückfrage 524)
            let texts = crate::uitext::ui_texts();
            for (c, (&(_, _, has_filter), title)) in
                ML_COLUMNS.iter().zip(texts.columns.iter()).enumerate()
            {
                let w = crate::library::column_width(lib, c);
                let col = Rect::new(x, content.y, w, hh);
                if let Some((t, _)) = &head {
                    ops.push(Op::Image(t.clone(), 0, col, hclip));
                }
                let btn = filter.as_ref().filter(|_| has_filter);
                let mut right = x + w - b.right - btn.map_or(0, |f| f.1 + 2);
                if let Some((_, desc)) = sort.filter(|s| s.0 == c) {
                    let tclip = col.intersect(&hclip);
                    match &arrow {
                        Some((t, aw, ah, frames)) => {
                            let ar = Rect::new(
                                right - aw,
                                content.y + (hh - ah).div_euclid(2),
                                *aw,
                                *ah,
                            );
                            let k = u32::from(desc && *frames > 1);
                            ops.push(Op::Image(t.clone(), k, ar, tclip));
                            right -= aw + 2;
                        }
                        None => {
                            // Dreieck 7 × 4, Spitze nach oben (auf) bzw. unten (ab)
                            let color = hstyle.color | 0xFF00_0000;
                            let (ax, ay) = (right - 7, content.y + (hh - 4).div_euclid(2));
                            for r in 0..4 {
                                let row = if desc { r } else { 3 - r };
                                ops.push(Op::Fill(
                                    Rect::new(ax + r, ay + row, 7 - 2 * r, 1),
                                    color,
                                    tclip,
                                ));
                            }
                            right -= 9;
                        }
                    }
                }
                let tw = right - x - b.left;
                let trect = Rect::new(
                    x + b.left,
                    content.y + b.top,
                    tw.max(0),
                    hh - b.top - b.bottom,
                );
                let tclip = col.intersect(&hclip);
                let shown = self.ellipsize_cached(i, 0, title, trect.w, &hstyle);
                if let Some(l) = self.list_text(&hstyle, &shown, trect, tclip, tclip) {
                    ops.push(Op::Text(shown, l, tclip));
                }
                let mut btn_rect = None;
                if let Some((t, bw, bh)) = btn {
                    let br = Rect::new(
                        x + w - b.right - bw,
                        content.y + (hh - bh).div_euclid(2),
                        *bw,
                        *bh,
                    );
                    // N6: wirksamer Filter → Einzelbild 1 (Akzentfarbe), wenn vorhanden
                    // [UNBESTÄTIGT, Rückfrage 534]
                    let k = u32::from(
                        filtered.contains(&c)
                            && self
                                .image_named(&t.image)
                                .is_some_and(|im| im.frame_count() > 1),
                    );
                    ops.push(Op::Image(t.clone(), k, br, hclip));
                    btn_rect = Some(br);
                }
                heads.push((col.intersect(&hclip), btn_rect));
                x += w;
            }
            if let Some((t, _)) = &head {
                if x < content.right() {
                    ops.push(Op::Image(
                        t.clone(),
                        0,
                        Rect::new(x, content.y, content.right() - x, hh),
                        hclip,
                    ));
                }
            }
            if let Some((bt, bw, bh)) = sb {
                let y = content.bottom() - bh;
                let bar = Rect::new(content.x, y, content.w, bh);
                if let Some(bt) = bt.filter(|_| bw > 0) {
                    ops.push(Op::Image(
                        bt.clone(),
                        0,
                        Rect::new(content.x, y, bw, bh),
                        bar,
                    ));
                    ops.push(Op::Image(
                        bt,
                        4,
                        Rect::new(content.right() - bw, y, bw, bh),
                        bar,
                    ));
                }
                let track = Rect::new(content.x + bw, y, (content.w - 2 * bw).max(0), bh);
                if let Some(t) = self.ltex(i, "TextureBackgroundHorz") {
                    ops.push(Op::Image(t, 0, track, bar));
                }
                let len = (i64::from(track.w) * i64::from(content.w) / i64::from(total)) as i32;
                // Lage nach dem Bildlauf (W2; im Ruhezustand am linken Ende)
                let off = if max_hs > 0 {
                    (i64::from(track.w - len) * i64::from(hs) / i64::from(max_hs)) as i32
                } else {
                    0
                };
                let thumb = Rect::new(track.x + off, y, len, bh);
                if let Some(t) = self.ltex(i, "TextureThumbHorz") {
                    ops.push(Op::Image(t, 0, thumb, bar));
                }
                hbar = Some(crate::library::LibraryBar {
                    bar,
                    track,
                    thumb,
                    max: max_hs,
                    pos: hs,
                    page: rows_area.w,
                });
            }
        } else {
            // Alphabet-Index (§3.3) mit einer ausgewählten Zelle `*`
            let indent = self
                .lvalue(i, "AlphabeticIndexIndentBetweenCells")
                .and_then(props::parse_int)
                .unwrap_or(0);
            let cell_style =
                self.lstyle(i, "AlphabeticIndexCellFont", HAlign::Center, VAlign::Center);
            let sel_style = if self.lprop(i, "AlphabeticIndexCellFontSelected").is_some() {
                self.lstyle(
                    i,
                    "AlphabeticIndexCellFontSelected",
                    HAlign::Center,
                    VAlign::Center,
                )
            } else {
                cell_style.clone()
            };
            let ch_font = text::line_height(&self.fonts, &cell_style).unwrap_or(0);
            let cell_tex = self.limg(i, "AlphabeticIndexCell");
            let mut letter_inset = ML_INDEX_LETTER_INSET;
            let (ih, cell) = if let Some((ct, im)) = &cell_tex {
                let b = im.layout.map(|l| l.content_offsets).unwrap_or_default();
                if b.left > 0 {
                    letter_inset = b.left;
                }
                let ch = ch_font + 2 + b.top + b.bottom;
                let cw = 2 * ch + indent;
                // Index-Textur: Innenabstände B bestimmen Lage der Zelle und Indexhöhe (v0.7)
                let index_img = self.limg(i, "AlphabeticIndex");
                let ib = index_img
                    .as_ref()
                    .and_then(|(_, im)| im.layout.map(|l| l.content_offsets))
                    .unwrap_or_default();
                let ih = ib.top + ch + 2 * indent + ib.bottom;
                let index = Rect::new(content.x, content.y, content.w, ih);
                if let Some((t, _)) = index_img {
                    ops.push(Op::Image(t, 0, index, content));
                }
                // Zelle an der Inhaltsecke plus B links/oben, nicht um den Abstand eingerückt;
                // ausgewählt Einzelbild 2, sonst 0 (W2, Rückfrage 223)
                let cell = Rect::new(content.x + ib.left, content.y + ib.top, cw, ch);
                let all = lib.is_none_or(|l| l.index_selected.is_none());
                ops.push(Op::Image(
                    ct.clone(),
                    if all { 2 } else { 0 },
                    cell,
                    content,
                ));
                // Buchstaben (X6): Zellen direkt rechts daneben (X7, Rückfrage 271)
                if let Some(l) = lib {
                    for k in 0..l.index.len() {
                        let c = Rect::new(cell.x + (k as i32 + 1) * cw, cell.y, cw, ch);
                        let sel = l.index_selected == Some(k);
                        ops.push(Op::Image(ct.clone(), if sel { 2 } else { 0 }, c, content));
                        letter_rects.push(c);
                    }
                }
                (ih, cell)
            } else {
                // ohne Texturen (beobachtet bei Tahoma −11: Zelle 39×19, Index 27); für andere
                // Größen aus h abgeleitet [UNBESTÄTIGT]
                let ch = ch_font + 6;
                let cw = 2 * ch + 1;
                let ih = ch + 8;
                let white = 0xFFFF_FFFF;
                ops.push(Op::Fill(
                    Rect::new(content.x, content.y, content.w, ih),
                    white,
                    content,
                ));
                for k in 1..ih {
                    let v = index_gray(k, ih);
                    let c = 0xFF00_0000 | v << 16 | v << 8 | v;
                    ops.push(Op::Fill(
                        Rect::new(content.x, content.y + k, content.w, 1),
                        c,
                        content,
                    ));
                }
                let cell = Rect::new(content.x + 2, content.y + 2, cw, ch);
                let mark = |ops: &mut Vec<Op>, c: Rect| {
                    ops.push(Op::Fill(c, 0xFF00_0000, content));
                    ops.push(Op::Fill(shrink(c, 1), 0xFFFF_B22F, content));
                };
                if lib.is_none_or(|l| l.index_selected.is_none()) {
                    mark(&mut ops, cell);
                }
                // Buchstaben (X6): gewählte Zelle wie „*“, die übrigen nur Text
                if let Some(l) = lib {
                    for k in 0..l.index.len() {
                        let c = Rect::new(cell.x + (k as i32 + 1) * cw, cell.y, cw, ch);
                        if l.index_selected == Some(k) {
                            mark(&mut ops, c);
                        }
                        letter_rects.push(c);
                    }
                }
                (ih, cell)
            };
            let cclip = cell.intersect(&content);
            let all = lib.is_none_or(|l| l.index_selected.is_none());
            let star_style = if all { &sel_style } else { &cell_style };
            if let Some(l) = self.list_text(star_style, "*", cell, cclip, cclip) {
                ops.push(Op::Text("*".into(), l, cclip));
            }
            if let Some(lib) = lib {
                for (k, c) in letter_rects.iter().enumerate() {
                    let mut st = if lib.index_selected == Some(k) {
                        sel_style.clone()
                    } else {
                        cell_style.clone()
                    };
                    // linksbündig hinter dem Zellenbeginn (Y6, Antwort 271), `*` bleibt mittig
                    st.halign = HAlign::Left;
                    let clip = c.intersect(&content);
                    let t = &lib.index[k];
                    let tr = index_letter_rect(*c, letter_inset);
                    if let Some(l) = self.list_text(&st, t, tr, clip, clip) {
                        ops.push(Op::Text(t.clone(), l, clip));
                    }
                }
            }
            cell_rect = cell;
            rows_area = Rect::new(
                content.x,
                content.y + ih,
                content.w,
                (content.h - ih).max(0),
            );
            // BUG-087: senkrechte Leiste auch am Baum (wie an der Tabelle, F6b), wenn nicht
            // alle Knoten passen und keine `ScrollBar` des Skins an den Baum gebunden ist
            let pitch0 = rh + i32::from(grid.is_some() && hgrid);
            let nrows = lib.map_or(0, |l| l.tree.len());
            let vis = if pitch0 > 0 {
                ((rows_area.h + pitch0 - rh) / pitch0).max(1) as usize
            } else {
                1
            };
            let vw = if nrows > vis && !self.has_skin_scrollbar(i) {
                self.ml_vbar_width(i).min(rows_area.w / 2)
            } else {
                0
            };
            rows_area.w -= vw;
            self.rows(&mut ops, i, rows_area, rh, grid.filter(|_| hgrid));
            if let Some(l) = lib {
                let pitch = rh + i32::from(grid.is_some() && hgrid);
                self.ml_tree_rows(&mut ops, i, l, rows_area, rh, pitch);
            }
            if vw > 0 {
                let max = nrows.saturating_sub(vis) as i32;
                let pos = lib.map_or(0, |l| l.tree_scroll as i32).clamp(0, max);
                vbar = Some(self.ml_vbar(
                    &mut ops,
                    i,
                    Rect::new(rows_area.right(), rows_area.y, vw, rows_area.h),
                    (pos, max, vis as i32, nrows as i32),
                ));
            }
        }
        let pitch = rh + i32::from(grid.is_some() && hgrid);
        let geom = ListGeom {
            table,
            rows: rows_area,
            rh,
            pitch,
            cell: cell_rect,
            letters: letter_rects,
            rect: r,
            max_hscroll: max_hs,
            cols_x,
            hbar,
            vbar,
            header,
            heads,
        };
        (ops, Some(geom))
    }

    /// BUG-087: Breite der senkrechten Leiste des Baums: größte Einzelbildbreite der
    /// senkrechten Texturen, sonst die Höhe der waagerechten Leiste, sonst [`ML_VBAR_WIDTH`].
    fn ml_vbar_width(&self, i: usize) -> i32 {
        let w = |name: &str| {
            self.limg(i, name)
                .and_then(|(_, im)| im.frame_rect(0).map(|f| f.width as i32))
        };
        let h = |name: &str| {
            self.limg(i, name)
                .and_then(|(_, im)| im.frame_rect(0).map(|f| f.height as i32))
        };
        [
            w("TextureButtonsVert"),
            w("TextureBackgroundVert"),
            w("TextureThumbVert"),
        ]
        .into_iter()
        .flatten()
        .max()
        .filter(|&w| w > 0)
        .or_else(|| {
            [
                h("TextureButtonsHorz"),
                h("TextureBackgroundHorz"),
                h("TextureThumbHorz"),
            ]
            .into_iter()
            .flatten()
            .max()
            .filter(|&h| h > 0)
        })
        .unwrap_or(ML_VBAR_WIDTH)
    }

    /// Senkrechte Leiste der Tabelle in `bar` zeichnen (F6b, BUG-040); `(lage, max, seite,
    /// zeilen)` in Zeilen. Texturen `TextureButtonsVert` (Einzelbild 0 oben, 4 unten),
    /// `TextureBackgroundVert`, `TextureThumbVert` nach dem Muster der waagerechten Leiste
    /// [UNBESTÄTIGT: Namen]; ersatzweise deren waagerechte Texturen bzw. graue Flächen.
    fn ml_vbar(
        &self,
        ops: &mut Vec<Op>,
        i: usize,
        bar: Rect,
        (pos, max, page, rows): (i32, i32, i32, i32),
    ) -> crate::library::LibraryBar {
        let buttons = self.limg(i, "TextureButtonsVert").and_then(|(t, im)| {
            let f = im.frame_rect(0)?;
            Some((t, f.height as i32))
        });
        let bh = buttons.as_ref().map_or(0, |b| b.1).min(bar.h / 3);
        if let Some((t, _)) = buttons.as_ref().filter(|_| bh > 0) {
            ops.push(Op::Image(
                t.clone(),
                0,
                Rect::new(bar.x, bar.y, bar.w, bh),
                bar,
            ));
            ops.push(Op::Image(
                t.clone(),
                4,
                Rect::new(bar.x, bar.bottom() - bh, bar.w, bh),
                bar,
            ));
        }
        let track = Rect::new(bar.x, bar.y + bh, bar.w, (bar.h - 2 * bh).max(0));
        let len = if rows > 0 {
            (i64::from(track.h) * i64::from(page) / i64::from(rows)) as i32
        } else {
            track.h
        }
        .clamp(track.h.min(ML_VBAR_MIN_THUMB), track.h);
        let off = if max > 0 {
            (i64::from(track.h - len) * i64::from(pos) / i64::from(max)) as i32
        } else {
            0
        };
        let thumb = Rect::new(track.x, track.y + off, track.w, len);
        let tex = |a: &str, b: &str| self.ltex(i, a).or_else(|| self.ltex(i, b));
        match tex("TextureBackgroundVert", "TextureBackgroundHorz") {
            Some(t) => ops.push(Op::Image(t, 0, track, bar)),
            None => ops.push(Op::Fill(track, ML_VBAR_TRACK, bar)),
        }
        match tex("TextureThumbVert", "TextureThumbHorz") {
            Some(t) => ops.push(Op::Image(t, 0, thumb, bar)),
            None => ops.push(Op::Fill(thumb, ML_VBAR_THUMB, bar)),
        }
        crate::library::LibraryBar {
            bar,
            track,
            thumb,
            max,
            pos,
            page,
        }
    }

    /// Ist eine senkrechte `ScrollBar` des Skins an die Bibliotheksliste `k` gebunden (F6b)?
    pub(in crate::form) fn has_skin_scrollbar(&self, k: usize) -> bool {
        (0..self.nodes.len())
            .any(|s| self.scrollbar_target(s) == Some(super::scroll::ScrollTarget::Library(k)))
    }

    /// Ist `k` eine Bibliotheksliste (`MLTable`, `MLGroupingTree`)?
    pub(in crate::form) fn is_library_list(&self, k: usize) -> bool {
        self.nodes[k].link.as_deref().is_some_and(|l| {
            l.eq_ignore_ascii_case("MLTable") || l.eq_ignore_ascii_case("MLGroupingTree")
        })
    }

    /// (Zeilen gesamt, ganz sichtbare Zeilen, erste sichtbare, Zeilenabstand) der
    /// Bibliotheksliste `k` (F6b, Bildlaufleisten des Skins).
    pub(in crate::form) fn library_list_metrics(&self, k: usize) -> Option<(i32, i32, i32, i32)> {
        let g = self.list_geom(k)?;
        let lib = self.pin_source.library();
        let (len, first) = match lib {
            Some(l) if g.table => (l.rows.len(), l.scroll),
            Some(l) => (l.tree.len(), l.tree_scroll),
            None => (0, 0),
        };
        let vis = if g.pitch > 0 {
            ((g.rows.h + g.pitch - g.rh) / g.pitch).max(1)
        } else {
            1
        };
        Some((len as i32, vis, first as i32, g.pitch.max(1)))
    }

    /// Gewünschter Bildlauf einer Bibliotheksliste durch eine `ScrollBar` des Skins (F6b):
    /// (Tabelle?, erste sichtbare Zeile); der Player übernimmt ihn in seinen Inhalt.
    pub fn take_library_scroll(&mut self) -> Option<(bool, usize)> {
        self.library_scroll.take()
    }

    /// Textstil der Zeilen (`Font`) und Abstände `RowContentOffsets`.
    fn ml_row_style(&self, i: usize) -> (TextStyle, [i32; 4]) {
        let style = self.lstyle(i, "Font", HAlign::Left, VAlign::Center);
        let off = self
            .lprop(i, "RowContentOffsets")
            .and_then(offsets4)
            .unwrap_or([0; 4]);
        (style, off)
    }

    /// Abstände des Zelltexts: `RowContentOffsets`, ohne sie links und rechts
    /// [`ML_TABLE_TEXT_INSET`] bzw. [`ML_TREE_TEXT_INSET`] (X7, Rückfrage 271; rechts Y6).
    fn ml_text_offsets(&self, i: usize, table: bool) -> (TextStyle, [i32; 4]) {
        let style = self.lstyle(i, "Font", HAlign::Left, VAlign::Center);
        let off = self
            .lprop(i, "RowContentOffsets")
            .and_then(offsets4)
            .unwrap_or_else(|| ml_default_offsets(table));
        (style, off)
    }

    /// S10 (BUG-065): Schriftfarbe einer Bibliothekszeile aus der Stilgruppe (`RowColor*Text`,
    /// als Wert oder `ID`): fokussiert `RowColorFocusedText`, ausgewählt
    /// `RowColorSelectedText` bzw. `RowColorSelectedTextInactive` (jeweils die anderen
    /// ersatzweise), unter der Maus `RowColorHoveredText`, sonst `RowColorText`; ohne diese
    /// die Farbe der Schrift `Font`.
    ///
    /// Antwort 545 (BUG-107/108): `RowColorHoveredText` gilt nur mit Alpha > 0, sonst die
    /// normale Textfarbe (M5/Messa: `Skin.Color.None`, also keine Hervorhebung).
    fn ml_text_color(&self, i: usize, font: u32, focus: bool, sel: bool, hover: bool) -> u32 {
        if hover && !focus && !sel {
            if let Some(c) = self.ml_visible_color(i, "RowColorHoveredText") {
                return c;
            }
        }
        const FOCUS: [&str; 3] = [
            "RowColorFocusedText",
            "RowColorSelectedText",
            "RowColorSelectedTextInactive",
        ];
        const SEL: [&str; 3] = [
            "RowColorSelectedText",
            "RowColorSelectedTextInactive",
            "RowColorFocusedText",
        ];
        let names: &[&str] = if focus {
            &FOCUS
        } else if sel {
            &SEL
        } else {
            &[]
        };
        names
            .iter()
            .chain(std::iter::once(&"RowColorText"))
            .find_map(|n| self.ml_color(i, n))
            .unwrap_or(font)
    }

    /// Antwort 545: Farbe `name` nur, wenn sie nicht ganz durchsichtig ist (Alpha > 0).
    fn ml_visible_color(&self, i: usize, name: &str) -> Option<u32> {
        self.ml_color(i, name).filter(|c| c >> 24 != 0)
    }

    /// Farbe `name` einer Bibliotheksliste: wie [`Self::lcolor`], beim Gruppierungsbaum
    /// außerdem aus `StyleTreeList` (auch unter `StyleFilterBox`, nach der Umwandlung,
    /// `skin-migration.md` v0.5 §4.7).
    fn ml_color(&self, i: usize, name: &str) -> Option<u32> {
        self.lcolor(i, name).or_else(|| {
            let ps = &self.nodes[i].properties;
            let tree = find_in(ps, "StyleTreeList").or_else(|| {
                find_in(ps, "StyleFilterBox").and_then(|f| find_in(&f.children, "StyleTreeList"))
            })?;
            let e = find_in(&tree.children, name)?;
            let c = ColorRef::parse_property(e, &mut Vec::new())?;
            self.resources.resolve_color(&c)
        })
    }

    /// Fläche einer ausgewählten Zeile: Schriftfarbe mit Deckkraft 0x50 [Festlegung W2,
    /// Rückfrage 223]; Fokus als 1 Pixel Rahmen in der Schriftfarbe mit Deckkraft 0xA0.
    /// Antwort 545: unter der Maus vorher `hover` (`RowColorHovered` mit Alpha > 0) – nach
    /// Zeilen-/Wechselfarbe, vor Auswahl und Fokus.
    #[allow(clippy::too_many_arguments)]
    fn ml_mark_row(
        ops: &mut Vec<Op>,
        row: Rect,
        area: Rect,
        color: u32,
        sel: bool,
        focus: bool,
        hover: Option<u32>,
    ) {
        let rgb = color & 0x00FF_FFFF;
        if let Some(h) = hover {
            ops.push(Op::Fill(row, h, area));
        }
        if sel {
            ops.push(Op::Fill(row, 0x5000_0000 | rgb, area));
        }
        if focus {
            let c = 0xA000_0000 | rgb;
            for e in [
                Rect::new(row.x, row.y, row.w, 1),
                Rect::new(row.x, row.bottom() - 1, row.w, 1),
                Rect::new(row.x, row.y + 1, 1, (row.h - 2).max(0)),
                Rect::new(row.right() - 1, row.y + 1, 1, (row.h - 2).max(0)),
            ] {
                ops.push(Op::Fill(e, c, area));
            }
        }
    }

    /// Zeilen der Tabelle (W2): je Spalte der Zelltext, links um `RowContentOffsets` eingerückt,
    /// gekürzt wie die Kopfzeile; Spalten ab `x0` (nach waagerechtem Bildlauf).
    #[allow(clippy::too_many_arguments)]
    fn ml_table_rows(
        &self,
        ops: &mut Vec<Op>,
        i: usize,
        lib: &crate::library::LibraryView,
        area: Rect,
        rh: i32,
        pitch: i32,
        x0: i32,
    ) {
        let (base, [ol, _, or, _]) = self.ml_text_offsets(i, true);
        let plain = self.ml_text_color(i, base.color, false, false, false);
        let hot = self.ml_visible_color(i, "RowColorHovered");
        let mut y = area.y;
        for k in lib.scroll..lib.rows.len() {
            if y >= area.bottom() {
                break;
            }
            let row = Rect::new(area.x, y, area.w, rh);
            let (sel, focus) = (lib.is_selected(k), lib.focus == Some(k));
            let hover = self.library_hover == Some(crate::library::LibraryHit::Row(k));
            Self::ml_mark_row(ops, row, area, plain, sel, focus, hot.filter(|_| hover));
            let mut style = base.clone();
            style.color = self.ml_text_color(i, base.color, focus, sel, hover);
            let mut x = x0;
            for c in 0..ML_COLUMNS.len() {
                let w = crate::library::column_width(Some(lib), c);
                let cell = lib.rows[k].get(c).map(String::as_str).unwrap_or("");
                if !cell.is_empty() && x + w > area.x && x < area.right() {
                    let tr = Rect::new(x + ol, y, (w - ol - or).max(0), rh);
                    let clip = Rect::new(x, y, w, rh).intersect(&area);
                    let shown = self.ellipsize_cached(i, 1, cell, tr.w, &style);
                    if let Some(l) = self.list_text(&style, &shown, tr, clip, clip) {
                        ops.push(Op::Text(shown, l, clip));
                    }
                }
                x += w;
            }
            y += pitch;
        }
    }

    /// Knoten des Baums (W2): Beschriftung eingerückt um `RowContentOffsets` links und
    /// [`crate::library::TREE_INDENT`] je Ebene.
    fn ml_tree_rows(
        &self,
        ops: &mut Vec<Op>,
        i: usize,
        lib: &crate::library::LibraryView,
        area: Rect,
        rh: i32,
        pitch: i32,
    ) {
        let (base, [ol, _, or, _]) = self.ml_text_offsets(i, false);
        let plain = self.ml_text_color(i, base.color, false, false, false);
        let hot = self.ml_visible_color(i, "RowColorHovered");
        let mut y = area.y;
        for k in lib.tree_scroll..lib.tree.len() {
            if y >= area.bottom() {
                break;
            }
            let node = &lib.tree[k];
            let row = Rect::new(area.x, y, area.w, rh);
            let sel = lib.tree_selected == Some(k);
            let hover = self.library_hover == Some(crate::library::LibraryHit::TreeNode(k));
            Self::ml_mark_row(ops, row, area, plain, sel, false, hot.filter(|_| hover));
            // der gewählte Knoten ist zugleich der fokussierte
            let mut style = base.clone();
            style.color = self.ml_text_color(i, base.color, sel, sel, hover);
            let ind = ol + crate::library::TREE_INDENT * i32::from(node.depth);
            let tr = Rect::new(area.x + ind, y, (area.w - ind - or).max(0), rh);
            let clip = row.intersect(&area);
            let shown = self.ellipsize_cached(i, 2, &node.label, tr.w, &style);
            if let Some(l) = self.list_text(&style, &shown, tr, clip, clip) {
                ops.push(Op::Text(shown, l, clip));
            }
            y += pitch;
        }
    }

    /// Bibliothekslisten dieses Formulars (sichtbar, mit Fläche).
    /// Gekürzter Text einer Zelle von Liste `i` (Art `kind`: Kopf, Zeile, Baum), zwischen-
    /// gespeichert (N5, BUG-085). Die Schrift ist je Liste und Art fest, nur die Farbe wechselt.
    fn ellipsize_cached(&self, i: usize, kind: u8, s: &str, w: i32, style: &TextStyle) -> String {
        let key = (i, kind, w, s.to_owned());
        if let Some(v) = self.ellipsis_cache.borrow().get(&key) {
            return v.clone();
        }
        let shown = ellipsize(s, w, &|t| text::measure(&self.fonts, style, t));
        let mut c = self.ellipsis_cache.borrow_mut();
        if c.len() > 20_000 {
            c.clear();
        }
        c.insert(key, shown.clone());
        shown
    }

    /// Nur die Lage der Liste `k`, ohne Texte zu setzen (Trefferprüfung, Maße; N5, BUG-085).
    fn list_geom(&self, k: usize) -> Option<ListGeom> {
        self.geom_only.set(true);
        let g = self.list_ops_geom(k).1;
        self.geom_only.set(false);
        g
    }

    /// Text einer Liste setzen; bei [`Self::list_geom`] nicht (dort zählt nur die Lage).
    fn list_text(
        &self,
        style: &TextStyle,
        s: &str,
        rect: Rect,
        clip: Rect,
        shadow_clip: Rect,
    ) -> Option<text::TextLayout> {
        if self.geom_only.get() {
            return None;
        }
        text::layout_text_in(&self.fonts, style, s, rect, clip, shadow_clip)
    }

    fn ml_lists(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.nodes.len()).filter(|&k| {
            let n = &self.nodes[k];
            n.visible
                && !n.rect.is_empty()
                && n.link.as_deref().is_some_and(|l| {
                    l.eq_ignore_ascii_case("MLTable") || l.eq_ignore_ascii_case("MLGroupingTree")
                })
        })
    }

    /// Treffer in Baum oder Tabelle der Bibliothek unter (`x`, `y`), auch in eingebetteten
    /// Formularen (W2).
    pub fn library_hit(&self, x: i32, y: i32) -> Option<crate::library::LibraryHit> {
        self.library_hit_own(x, y)
            .or_else(|| self.docked.iter().find_map(|d| d.form.library_hit(x, y)))
    }

    /// S10 (BUG-065): Zeile unter der Maus (Tabelle bzw. Baum) für `RowColorHoveredText`,
    /// auch in eingebetteten Formularen; `None` beim Verlassen. `true` bei Änderung.
    pub(in crate::form) fn update_library_hover(&mut self, at: Option<(i32, i32)>) -> bool {
        use crate::library::LibraryHit;
        let hit = at
            .and_then(|(x, y)| self.library_hit_own(x, y))
            .filter(|h| matches!(h, LibraryHit::Row(_) | LibraryHit::TreeNode(_)));
        let mut changed = hit != self.library_hover;
        self.library_hover = hit;
        for d in &mut self.docked {
            changed |= d.form.update_library_hover(at);
        }
        changed
    }

    fn library_hit_own(&self, x: i32, y: i32) -> Option<crate::library::LibraryHit> {
        use crate::library::LibraryHit;
        let lib = self.pin_source.library();
        for k in self.ml_lists() {
            if !self.nodes[k].rect.contains(x, y) {
                continue;
            }
            let Some(g) = self.list_geom(k) else {
                continue;
            };
            let row_at = |first: usize, len: usize| -> Option<usize> {
                if !g.rows.contains(x, y) || g.pitch <= 0 {
                    return None;
                }
                let d = y - g.rows.y;
                if d % g.pitch >= g.rh {
                    return None;
                }
                let r = first + (d / g.pitch) as usize;
                (r < len).then_some(r)
            };
            if g.table && g.header.contains(x, y) {
                // BUG-090: Spaltengrenze (± ML_DIVIDER_GRIP) vor Filterknopf und Kopf
                if let Some(c) = g
                    .heads
                    .iter()
                    .position(|(col, _)| (x - col.right()).abs() <= ML_DIVIDER_GRIP)
                {
                    return Some(LibraryHit::HeaderDivider(c));
                }
                // N6: Filterknopf (etwas großzügiger gefasst) vor dem Kopf
                for (c, (col, btn)) in g.heads.iter().enumerate() {
                    if btn.is_some_and(|b| {
                        Rect::new(b.x - 2, g.header.y, b.w + 4, g.header.h).contains(x, y)
                    }) {
                        return Some(LibraryHit::HeaderFilter(c));
                    }
                    if col.contains(x, y) {
                        return Some(LibraryHit::Header(c));
                    }
                }
                return Some(LibraryHit::Table);
            }
            return Some(if g.table {
                match lib.and_then(|l| row_at(l.scroll, l.rows.len())) {
                    Some(r) => LibraryHit::Row(r),
                    None => LibraryHit::Table,
                }
            } else if g.cell.contains(x, y) {
                LibraryHit::TreeAll
            } else if let Some(k) = g.letters.iter().position(|c| c.contains(x, y)) {
                LibraryHit::IndexCell(k)
            } else {
                match lib.and_then(|l| row_at(l.tree_scroll, l.tree.len())) {
                    Some(r) => LibraryHit::TreeNode(r),
                    None => LibraryHit::Tree,
                }
            });
        }
        None
    }

    /// Stern unter (`x`, `y`) in den Spalten „Rating“/„User Rating“ der Tabelle (W4, nach
    /// Antwort 227): (Zeile, Stern 1…5). Die Sterne stehen ab `RowContentOffsets` links, je
    /// Stern die Breite von „★“ in der Zeilenschrift; ein leeres Feld (Bewertung 0) nimmt die
    /// Klicks an denselben Stellen an.
    pub fn library_rating_at(&self, x: i32, y: i32) -> Option<(usize, u8)> {
        use crate::library::LibraryHit;
        let LibraryHit::Row(row) = self.library_hit(x, y)? else {
            return None;
        };
        self.ml_lists()
            .filter(|&k| self.nodes[k].rect.contains(x, y))
            .find_map(|k| {
                let g = self.list_geom(k).filter(|g| g.table)?;
                let (style, [ol, ..]) = self.ml_row_style(k);
                let star_w = text::measure(&self.fonts, &style, "\u{2605}")
                    .filter(|&w| w > 0)
                    .unwrap_or(10);
                let mut cx = g.cols_x;
                let lib = self.pin_source.library();
                for (c, (name, _, _)) in ML_COLUMNS.iter().enumerate() {
                    let w = crate::library::column_width(lib, c);
                    let name = *name;
                    if (cx..cx + w).contains(&x) && (name == "Rating" || name == "User Rating") {
                        let k = (x - cx - ol).div_euclid(star_w);
                        return (0..5).contains(&k).then_some((row, k as u8 + 1));
                    }
                    cx += w;
                }
                None
            })
            .or_else(|| {
                self.docked
                    .iter()
                    .find_map(|d| d.form.library_rating_at(x, y))
            })
    }

    /// N6: Untere Kante der Kopfzeile der Bibliothekstabelle (Lage des Filtermenüs, §3a Nr. 2).
    pub fn library_header_bottom(&self) -> Option<i32> {
        self.ml_lists()
            .find_map(|k| {
                let g = self.list_geom(k).filter(|g| g.table)?;
                (g.header.h > 0).then(|| g.header.bottom())
            })
            .or_else(|| {
                self.docked
                    .iter()
                    .find_map(|d| d.form.library_header_bottom())
            })
    }

    /// Maße der Bibliothekslisten (W2): ganz sichtbare Zeilen, größter waagerechter Bildlauf.
    pub fn library_metrics(&self) -> crate::library::LibraryMetrics {
        let mut m = crate::library::LibraryMetrics::default();
        let mut found = false;
        for k in self.ml_lists() {
            let Some(g) = self.list_geom(k) else {
                continue;
            };
            found = true;
            let n = if g.pitch > 0 {
                ((g.rows.h + g.pitch - g.rh) / g.pitch).max(1) as usize
            } else {
                1
            };
            if g.table {
                m.table_rows = n;
                m.max_hscroll = g.max_hscroll;
                m.hbar = g.hbar;
                m.vbar = g.vbar;
            } else {
                m.tree_rows = n;
                m.tree_vbar = g.vbar;
            }
        }
        if !found {
            for d in &self.docked {
                let dm = d.form.library_metrics();
                if dm != crate::library::LibraryMetrics::default() {
                    return dm;
                }
            }
        }
        m
    }

    /// Rechteck der Tabelle bzw. des Baums der Bibliothek (W2, Tests und Ziehen).
    pub fn library_rect(&self, table: bool) -> Option<Rect> {
        let name = if table { "MLTable" } else { "MLGroupingTree" };
        self.ml_lists()
            .find(|&k| {
                self.nodes[k]
                    .link
                    .as_deref()
                    .is_some_and(|l| l.eq_ignore_ascii_case(name))
            })
            .map(|k| self.nodes[k].rect)
            .or_else(|| self.docked.iter().find_map(|d| d.form.library_rect(table)))
    }

    /// Leere Zeilen im Wechsel `RowColor1`/`RowColor2`, waagerechte Gitterlinien in `line`
    /// (§3.1).
    fn rows(&self, ops: &mut Vec<Op>, i: usize, area: Rect, rh: i32, line: Option<u32>) {
        let colors = [self.lcolor(i, "RowColor1"), self.lcolor(i, "RowColor2")];
        let pitch = rh + i32::from(line.is_some());
        let mut y = area.y;
        let mut k = 0usize;
        while y < area.bottom() {
            if let Some(c) = colors[k % 2] {
                ops.push(Op::Fill(Rect::new(area.x, y, area.w, rh), c, area));
            }
            if let Some(g) = line {
                ops.push(Op::Fill(Rect::new(area.x, y + rh, area.w, 1), g, area));
            }
            y += pitch;
            k += 1;
        }
    }

    /// Zeichnet die Liste `i` (§3).
    pub(super) fn render_list(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let er = self.nodes[i].rect;
        for op in self.list_ops(i) {
            match op {
                Op::Fill(r, c, oc) => {
                    if c >> 24 != 0 {
                        s.fill_rect(r, Pargb::from_argb(c), &oc.intersect(&er).intersect(clip));
                    }
                }
                Op::Image(t, frame, r, oc) => {
                    if let Some(img) = self.image_named(&t.image) {
                        let c = oc.intersect(&er).intersect(clip);
                        match self.tint_color(&t) {
                            Some((mode, color)) => {
                                let tinted = super::tint_image(img, mode, color);
                                draw_skin_image(s, &tinted, frame, r, &c);
                            }
                            None => draw_skin_image(s, img, frame, r, &c),
                        }
                    }
                }
                Op::Text(_, l, oc) => {
                    if self.text_enabled {
                        let c = oc.intersect(&er).intersect(clip);
                        if let Some((m, col)) = &l.shadow {
                            text::draw_mask(s, m, *col, &c);
                        }
                        text::draw_mask(s, &l.mask, l.color, &c);
                    }
                }
            }
        }
    }

    /// Texte der Liste `i` (Spaltenköpfe, `*`) für `--dump-rects` (§4).
    pub(super) fn list_texts(&self, i: usize) -> Vec<(String, TextLayout)> {
        let er = self.nodes[i].rect;
        self.list_ops(i)
            .into_iter()
            .filter_map(|op| match op {
                Op::Text(t, mut l, oc) => {
                    l.clip_to(&oc.intersect(&er));
                    Some((t, l))
                }
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Y6 (Antwort 271): rechts so viel Abstand wie links; Buchstabe ab dem Innenabstand.
    #[test]
    fn library_text_insets() {
        assert_eq!(ml_default_offsets(true), [4, 0, 4, 0]);
        assert_eq!(ml_default_offsets(false), [3, 0, 3, 0]);
        let c = Rect::new(59, 2, 35, 15);
        assert_eq!(
            index_letter_rect(c, ML_INDEX_LETTER_INSET),
            Rect::new(62, 2, 32, 15)
        );
        assert_eq!(index_letter_rect(c, 40).w, 0);
    }
}
