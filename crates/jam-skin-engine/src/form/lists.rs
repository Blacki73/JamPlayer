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
pub use playlist::{
    inactive_states, playlist_groups, search_matches, state_names,
    text_offset as playlist_text_offset, PlMetrics, PlRow, PlRowKind, PlaylistUi, FORMAT_MAIN_LINE,
    FORMAT_SECOND_LINE, GROUP_FORMAT_LINE,
};
pub use playlist_input::{moved_order, ListKey, Modifiers, DRAG_THRESHOLD};

/// Vorgabe-Spalten der Tabelle (§3.2): Kopf, Breite, Filterknopf.
pub const ML_COLUMNS: [(&str, i32, bool); 12] = [
    ("#", 100, true),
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

fn shrink(r: Rect, k: i32) -> Rect {
    Rect::new(r.x + k, r.y + k, (r.w - 2 * k).max(0), (r.h - 2 * k).max(0))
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
        [
            "ColumnHeader",
            "ColumnHeaderFilterButton",
            "TextureButtonsHorz",
            "TextureBackgroundHorz",
            "TextureThumbHorz",
            "AlphabeticIndex",
            "AlphabeticIndexCell",
        ]
        .iter()
        .filter_map(|p| self.ltex(i, p))
        .collect()
    }

    /// Zeichenschritte der Liste `i` (leer für `Playlist`, `DropWheel_*` und andere).
    fn list_ops(&self, i: usize) -> Vec<Op> {
        let n = &self.nodes[i];
        let Some(link) = n.link.as_deref() else {
            return Vec::new();
        };
        if link.eq_ignore_ascii_case("Playlist") {
            return self.playlist_ops(i);
        }
        let table = link.eq_ignore_ascii_case("MLTable");
        if !table && !link.eq_ignore_ascii_case("MLGroupingTree") {
            return Vec::new();
        }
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
        let [_, ot, _, ob] = self
            .lprop(i, "RowContentOffsets")
            .and_then(offsets4)
            .unwrap_or([0; 4]);
        let rh = (h + ot + ob).max(1);
        let rows_area;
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
            let total: i32 = ML_COLUMNS.iter().map(|c| c.1).sum();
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
            self.rows(&mut ops, i, rows_area, rh, grid.filter(|_| hgrid));
            if vgrid {
                if let Some(g) = grid {
                    let mut x = content.x;
                    for (_, w, _) in ML_COLUMNS {
                        x += w;
                        ops.push(Op::Fill(
                            Rect::new(x - 1, rows_area.y, 1, rows_area.h),
                            g,
                            rows_area,
                        ));
                    }
                }
            }
            let hclip = Rect::new(content.x, content.y, content.w, hh).intersect(&content);
            let filter = self
                .limg(i, "ColumnHeaderFilterButton")
                .and_then(|(t, im)| {
                    let f = im.frame_rect(0)?;
                    Some((t, f.width as i32, f.height as i32))
                });
            let mut x = content.x;
            for (title, w, has_filter) in ML_COLUMNS {
                let col = Rect::new(x, content.y, w, hh);
                if let Some((t, _)) = &head {
                    ops.push(Op::Image(t.clone(), 0, col, hclip));
                }
                let btn = filter.as_ref().filter(|_| has_filter);
                let tw = w - b.left - b.right - btn.map_or(0, |f| f.1 + 2);
                let trect = Rect::new(
                    x + b.left,
                    content.y + b.top,
                    tw.max(0),
                    hh - b.top - b.bottom,
                );
                let tclip = col.intersect(&hclip);
                let shown = ellipsize(title, trect.w, &|s| text::measure(&self.fonts, &hstyle, s));
                if let Some(l) =
                    text::layout_text_in(&self.fonts, &hstyle, &shown, trect, tclip, tclip)
                {
                    ops.push(Op::Text(shown, l, tclip));
                }
                if let Some((t, bw, bh)) = btn {
                    let br = Rect::new(
                        x + w - b.right - bw,
                        content.y + (hh - bh).div_euclid(2),
                        *bw,
                        *bh,
                    );
                    ops.push(Op::Image(t.clone(), 0, br, hclip));
                }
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
                if let Some(t) = self.ltex(i, "TextureThumbHorz") {
                    let len = (i64::from(track.w) * i64::from(content.w) / i64::from(total)) as i32;
                    ops.push(Op::Image(t, 0, Rect::new(track.x, y, len, bh), bar));
                }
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
            let (ih, cell) = if let Some((ct, im)) = &cell_tex {
                let b = im.layout.map(|l| l.content_offsets).unwrap_or_default();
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
                // Zelle an der Inhaltsecke plus B links/oben, nicht um den Abstand eingerückt
                let cell = Rect::new(content.x + ib.left, content.y + ib.top, cw, ch);
                ops.push(Op::Image(ct.clone(), 2, cell, content));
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
                ops.push(Op::Fill(cell, 0xFF00_0000, content));
                ops.push(Op::Fill(shrink(cell, 1), 0xFFFF_B22F, content));
                (ih, cell)
            };
            let cclip = cell.intersect(&content);
            if let Some(l) = text::layout_text_in(&self.fonts, &sel_style, "*", cell, cclip, cclip)
            {
                ops.push(Op::Text("*".into(), l, cclip));
            }
            rows_area = Rect::new(
                content.x,
                content.y + ih,
                content.w,
                (content.h - ih).max(0),
            );
            self.rows(&mut ops, i, rows_area, rh, grid.filter(|_| hgrid));
        }
        ops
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
