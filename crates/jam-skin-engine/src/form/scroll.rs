//! Bildlauf in Textbereichen (Testversion 0.5, Schritt W4): `LayoutScrollView` mit
//! senkrechtem Bildlauf und die Bildlaufleisten (`ScrollBar`, `skin-layout.md` §7.13) an einer
//! Playlist oder an einem `LayoutScrollView`.
//!
//! Regeln übertragen aus `skin-list-controls.md` §3.7 (Bildlauf der Playlist) und
//! `skin-layout.md` §7.13; was dort fehlt, ist Vorschlag (Rückfrage 228):
//! - Inhalt: die Nachkommen der Ansicht; ein Text ist so hoch wie seine Zeilen
//!   (Zeilenumbrüche × Zeilenhöhe der Schrift), mindestens so hoch wie sein Rechteck.
//! - `ScrollBarVert`: `Visibility` 1, wenn der Inhalt höher als die Ansicht ist; `Action` zeigt
//!   Lage und Seitengröße (Seite = Höhe der Ansicht). `ScrollBarHorz`: 0 (kein Umbruch, kein
//!   waagerechter Bildlauf).
//! - Mausrad: [`WHEEL_LINES`] Zeilen je Raste (Zeilenhöhe der Schrift), über der Ansicht und
//!   über ihrer Leiste.
//! - Leiste: Pfeile eine Zeile, Klick in die Bahn eine Seite in Richtung der Maus, Ziehen des
//!   Schiebers anteilig (der Griffpunkt bleibt unter der Maus).
//! - Tasten, wenn die Ansicht den Fokus hat (Klick hinein): ↑/↓ eine Zeile, Bild ↑/↓ eine
//!   Seite, Pos1/Ende an Anfang/Ende.
//! - Ändert sich der Text der Ansicht (anderer Titel), beginnt sie wieder oben.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use jam_render::Rect;

use super::{props, Form, HAlign, ListKey, NodeKind, VAlign};
use crate::expr::ExprValue;
use crate::text;

/// Zeilen je Raste des Mausrads über einem `LayoutScrollView` (W4).
pub const WHEEL_LINES: i32 = 3;

/// Zeilenhöhe, wenn die Ansicht keinen Text enthält.
const FALLBACK_LINE: i32 = 16;

/// Bildlauf eines `LayoutScrollView`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ScrollViewState {
    /// Versatz in Pixeln (0 = oben).
    pub offset: i32,
    /// Kennung der Texte beim letzten Layout (neuer Text → wieder oben).
    pub sig: u64,
}

/// Hervorgehobene Zeile eines mehrzeiligen Texts in einer Ansicht (X5, synchroner Liedtext).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineMark {
    /// Zeile (ab 0, Zeilen des Texts)
    pub line: usize,
    /// Textfarbe der Zeile (ARGB); `None` = fett in der Schriftfarbe
    pub color: Option<u32>,
}

/// Was eine Bildlaufleiste bewegt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::form) enum ScrollTarget {
    /// Playlist (Bindung `Playlist.Viewport` → `Action`, T4)
    Playlist(usize),
    /// `LayoutScrollView` (Bindung `Ansicht.ScrollBarVert` → `Action`, W4)
    View(usize),
    /// Bibliotheksliste `MLTable`/`MLGroupingTree` (Bindung `Liste.Viewport`/`Scrolling`/
    /// `ScrollBarVert` → `Action`, F6b BUG-040)
    Library(usize),
}

/// Lage einer senkrechten Bildlaufleiste ([`Form::scrollbar_geometry`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::form) struct ScrollGeometry {
    /// Was die Leiste bewegt.
    pub target: ScrollTarget,
    /// Bahn (oben, unten; absolut).
    pub track: (i32, i32),
    /// Schieber (oben absolut, Länge).
    pub thumb: Option<(i32, i32)>,
}

/// Schieber in einer Bahn der Länge `track` für Inhalt `content`, Seite `page` und Lage
/// `pos`: (Anfang relativ zur Bahn, Länge), mindestens `min_len` lang; `None`, wenn es nichts
/// zu blättern gibt (§7.13).
pub fn thumb_of(content: i32, page: i32, pos: i32, track: i32, min_len: i32) -> Option<(i32, i32)> {
    if content <= page || track <= 0 || page <= 0 {
        return None;
    }
    let len = ((i64::from(track) * i64::from(page)) / i64::from(content)) as i32;
    let len = len.max(min_len).min(track);
    let pos = pos.clamp(0, content - page);
    let at = (i64::from(track - len) * i64::from(pos) / i64::from(content - page)) as i32;
    Some((at, len))
}

impl Form {
    /// Ist `i` ein `LayoutScrollView`?
    pub(in crate::form) fn is_scroll_view(&self, i: usize) -> bool {
        self.nodes[i].class.eq_ignore_ascii_case("LayoutScrollView")
    }

    /// Alle Nachkommen von `i` (Hintergrund-Kinder und Steuerelemente, auch unsichtbare).
    fn descendants(&self, i: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self.nodes[i]
            .items
            .iter()
            .chain(&self.nodes[i].controls)
            .copied()
            .collect();
        while let Some(k) = stack.pop() {
            out.push(k);
            stack.extend(self.nodes[k].items.iter().chain(&self.nodes[k].controls));
        }
        out
    }

    /// Text eines Steuerelements mit Zeilenzahl und Zeilenhöhe; leerer Text zählt nicht.
    fn text_lines(&self, k: usize) -> Option<(String, i32, i32)> {
        if self.nodes[k].kind != NodeKind::Control {
            return None;
        }
        let t = self.text_of(k).filter(|t| !t.trim().is_empty())?;
        let lines = t.lines().count().max(1) as i32;
        let f = self.text_font_of(k);
        let style = self.make_style(&f, HAlign::Left, VAlign::Top);
        let line_h = text::line_height(&self.fonts, &style).unwrap_or(0);
        Some((t, lines, line_h))
    }

    /// Inhaltshöhe eines `LayoutScrollView` (V5, Antwort 212): größte Unterkante der
    /// sichtbaren Texte relativ zur Oberkante der Ansicht; ein Text zählt mit seinen Zeilen zu
    /// je einer Zeilenhöhe der Schrift. Leerer Text zählt nicht, Hintergrundobjekte mit ihrer
    /// Fläche (BUG-116). Unabhängig vom Bildlauf.
    pub fn scroll_view_content_height(&self, i: usize) -> i32 {
        self.content_height_at(i, self.scroll_view_offset(i))
    }

    /// Wie [`Form::scroll_view_content_height`], die Nachkommen um `off` nach oben verschoben.
    fn content_height_at(&self, i: usize, off: i32) -> i32 {
        let top = self.nodes[i].rect.y;
        let mut h = 0;
        let mut stack: Vec<usize> = self.nodes[i]
            .items
            .iter()
            .chain(&self.nodes[i].controls)
            .copied()
            .collect();
        while let Some(k) = stack.pop() {
            let n = &self.nodes[k];
            if !n.visible {
                continue;
            }
            stack.extend(n.items.iter().chain(&n.controls).copied());
            let y = n.rect.y + off - top;
            let Some((_, lines, line_h)) = self.text_lines(k) else {
                // BUG-116: Hintergrundobjekte (Container im Inhalt) zählen mit ihrer Fläche
                if n.kind == NodeKind::Background {
                    h = h.max(y + n.rect.h);
                }
                continue;
            };
            h = h.max(y + lines * line_h).max(y + n.rect.h);
        }
        h
    }

    /// Bildlauf der Ansicht `i` in Pixeln (0 = oben).
    pub fn scroll_view_offset(&self, i: usize) -> i32 {
        self.scroll_views.get(&i).map_or(0, |s| s.offset)
    }

    /// Größter Bildlauf der Ansicht `i`.
    pub fn scroll_view_max(&self, i: usize) -> i32 {
        (self.scroll_view_content_height(i) - self.nodes[i].rect.h).max(0)
    }

    /// Nach dem Layout der Ansicht `i`: Texte auf ihre Zeilen strecken, Bildlauf auf den
    /// Inhalt begrenzen (neuer Text → oben) und den Inhalt um den Bildlauf nach oben schieben.
    pub(super) fn apply_scroll_view(&mut self, i: usize) {
        let desc = self.descendants(i);
        let mut hasher = DefaultHasher::new();
        for &k in &desc {
            if let Some((t, lines, line_h)) = self.text_lines(k) {
                k.hash(&mut hasher);
                t.hash(&mut hasher);
                let r = &mut self.nodes[k].rect;
                r.h = r.h.max(lines * line_h);
            }
        }
        let sig = hasher.finish();
        let old = self.scroll_views.get(&i).copied().unwrap_or_default();
        let wanted = if old.sig == sig { old.offset } else { 0 };
        let max = (self.content_height_at(i, 0) - self.nodes[i].rect.h).max(0);
        let offset = wanted.clamp(0, max);
        self.scroll_views.insert(i, ScrollViewState { offset, sig });
        if offset != 0 {
            for k in desc {
                self.nodes[k].rect.y -= offset;
            }
        }
    }

    /// Mehrzeiliger Text `txt` des Elements `i` in einer Ansicht: je Zeile eine Lage im
    /// Zeilenabstand der Schrift untereinander, ab der Oberkante des Textrechtecks; Zeilen
    /// außerhalb der Ansicht und leere Zeilen entfallen. `None` für einzeiligen Text oder
    /// außerhalb einer Ansicht.
    pub(in crate::form) fn scroll_text_layouts(
        &self,
        i: usize,
        txt: &str,
    ) -> Option<Vec<(String, text::TextLayout)>> {
        if !txt.contains('\n') || self.nodes[i].kind != NodeKind::Control {
            return None;
        }
        let mut cur = self.nodes[i].parent;
        let view = loop {
            let c = cur?;
            if self.is_scroll_view(c) {
                break c;
            }
            cur = self.nodes[c].parent;
        };
        let style = self.make_style(&self.text_font_of(i), HAlign::Left, VAlign::Top);
        let lh = text::line_height(&self.fonts, &style).unwrap_or(0).max(1);
        let rect = self.text_rect(i);
        let vr = self.nodes[view].rect;
        let mark = self.line_marks.get(&i).copied();
        let mut out = Vec::new();
        for (k, line) in txt.lines().enumerate() {
            let lr = Rect::new(rect.x, rect.y + k as i32 * lh, rect.w, lh);
            if lr.bottom() <= vr.y || lr.y >= vr.bottom() || line.trim().is_empty() {
                continue;
            }
            let m = mark.filter(|m| m.line == k);
            let bold = m.is_some_and(|m| m.color.is_none());
            let mut l = self.text_layout_at(i, line.to_owned(), Some(lr), bold);
            if let (Some((_, layout)), Some(c)) = (l.as_mut(), m.and_then(|m| m.color)) {
                layout.color = c;
            }
            out.extend(l);
        }
        Some(out)
    }

    /// Zeile `mark` des mehrzeiligen Texts `i` hervorheben (X5; `None` = keine); `true` bei
    /// Änderung. Wirkt nur, solange `i` in einem `LayoutScrollView` steht.
    pub fn set_line_mark(&mut self, i: usize, mark: Option<LineMark>) -> bool {
        if i >= self.nodes.len() {
            return false;
        }
        let old = match mark {
            Some(m) => self.line_marks.insert(i, m),
            None => self.line_marks.remove(&i),
        };
        old != mark
    }

    /// Hervorgehobene Zeile des Texts `i` (X5).
    pub fn line_mark(&self, i: usize) -> Option<LineMark> {
        self.line_marks.get(&i).copied()
    }

    /// Ansicht über dem Element `i` (der nächste `LayoutScrollView` darüber).
    fn enclosing_view(&self, i: usize) -> Option<usize> {
        let mut cur = self.nodes.get(i)?.parent;
        while let Some(c) = cur {
            if self.is_scroll_view(c) {
                return Some(c);
            }
            cur = self.nodes[c].parent;
        }
        None
    }

    /// Zeile `line` des mehrzeiligen Texts `i` in seiner Ansicht (X5): (Ansicht, Oberkante der
    /// Zeile relativ zur Oberkante des Inhalts ohne Bildlauf, Zeilenhöhe). `None` außerhalb
    /// einer Ansicht.
    pub fn text_line_in_view(&self, i: usize, line: usize) -> Option<(usize, i32, i32)> {
        let view = self.enclosing_view(i)?;
        let style = self.make_style(&self.text_font_of(i), HAlign::Left, VAlign::Top);
        let lh = text::line_height(&self.fonts, &style).unwrap_or(0).max(1);
        let top = self.text_rect(i).y + self.scroll_view_offset(view) - self.nodes[view].rect.y;
        Some((view, top + line as i32 * lh, lh))
    }

    /// Text in einer Ansicht unter (`x`, `y`) und die Zeile darin (X5, Klick auf eine
    /// Liedtextzeile): (Element, Zeile). Nur sichtbare Zeilen innerhalb der Ansicht.
    pub fn text_line_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        (0..self.nodes.len()).rev().find_map(|i| {
            let n = &self.nodes[i];
            if n.kind != NodeKind::Control || !n.visible {
                return None;
            }
            let txt = self.text_of(i)?;
            let view = self.enclosing_view(i)?;
            let vr = self.nodes[view].rect;
            let r = self.text_rect(i);
            if !self.nodes[view].visible
                || x < r.x
                || x >= r.right()
                || y < vr.y.max(r.y)
                || y >= vr.bottom()
            {
                return None;
            }
            let (_, _, lh) = self.text_line_in_view(i, 0)?;
            let k = ((y - r.y) / lh) as usize;
            (k < txt.lines().count()).then_some((i, k))
        })
    }

    /// Elemente mit einer Bindung an `source`.`pin` (z. B. `prvPlayingFileInfo`.`LiveLyrics`).
    pub fn nodes_bound_to(&self, source: &str, pin: &str) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| {
                self.nodes[i].bindings.iter().any(|b| {
                    b.source.eq_ignore_ascii_case(source) && b.source_pin.eq_ignore_ascii_case(pin)
                })
            })
            .collect()
    }

    /// Zeilenhöhe der Ansicht `i`: die größte ihrer Texte, ohne Text [`FALLBACK_LINE`].
    pub fn scroll_view_line(&self, i: usize) -> i32 {
        self.descendants(i)
            .into_iter()
            .filter_map(|k| self.text_lines(k).map(|t| t.2))
            .max()
            .filter(|&h| h > 0)
            .unwrap_or(FALLBACK_LINE)
    }

    /// Bildlauf der Ansicht `i` auf `offset` setzen (begrenzt) und neu anordnen; `true` bei
    /// Änderung.
    pub fn set_scroll_view_offset(&mut self, i: usize, offset: i32) -> bool {
        if i >= self.nodes.len() || !self.is_scroll_view(i) {
            return false;
        }
        let to = offset.clamp(0, self.scroll_view_max(i));
        let Some(st) = self.scroll_views.get_mut(&i) else {
            return false;
        };
        if st.offset == to {
            return false;
        }
        st.offset = to;
        self.recompute();
        true
    }

    /// Bildlauf der Ansicht `i` um `dy` Pixel (positiv = weiter nach unten).
    pub fn scroll_view_by(&mut self, i: usize, dy: i32) -> bool {
        let cur = self.scroll_view_offset(i);
        self.set_scroll_view_offset(i, cur.saturating_add(dy))
    }

    /// Taste für die Ansicht `i` (Vorschlag W4): ↑/↓ eine Zeile, Bild ↑/↓ eine Seite,
    /// Pos1/Ende; andere Tasten wirken nicht.
    pub fn scroll_view_key(&mut self, i: usize, key: ListKey) -> bool {
        let line = self.scroll_view_line(i);
        let page = self.nodes[i].rect.h.max(1);
        match key {
            ListKey::Up => self.scroll_view_by(i, -line),
            ListKey::Down => self.scroll_view_by(i, line),
            ListKey::PageUp => self.scroll_view_by(i, -page),
            ListKey::PageDown => self.scroll_view_by(i, page),
            ListKey::Home => self.set_scroll_view_offset(i, 0),
            ListKey::End => self.set_scroll_view_offset(i, i32::MAX),
            _ => false,
        }
    }

    /// Mausrad über der Ansicht `i`: [`WHEEL_LINES`] Zeilen je Raste (positiv = hoch).
    pub fn scroll_view_wheel(&mut self, i: usize, notches: f64) -> bool {
        let line = f64::from(self.scroll_view_line(i) * WHEEL_LINES);
        self.scroll_view_by(i, -(notches * line).round() as i32)
    }

    /// Ansicht, zu der `k` gehört: `k` selbst, der nächste `LayoutScrollView` darüber oder die
    /// Ansicht, deren Lage die Leiste `k` zeigt.
    pub(in crate::form) fn scroll_view_of(&self, k: usize) -> Option<usize> {
        if let Some(ScrollTarget::View(v)) = self.scrollbar_target(k) {
            return Some(v);
        }
        let mut cur = Some(k);
        while let Some(c) = cur {
            if self.is_scroll_view(c) {
                return Some(c);
            }
            cur = self.nodes[c].parent;
        }
        None
    }

    /// Innerste sichtbare Ansicht unter (`x`, `y`) in diesem Formular.
    pub(in crate::form) fn scroll_view_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.nodes.len()).rev().find(|&k| {
            self.is_scroll_view(k) && self.nodes[k].visible && self.nodes[k].rect.contains(x, y)
        })
    }

    /// `LayoutScrollView.ScrollBarVert`: 1, wenn der Inhalt höher als die Ansicht ist
    /// (Antwort 212 [UNBESTÄTIGT]); `ScrollBarHorz`: 0 (Text wird nicht umbrochen).
    pub(in crate::form) fn scroll_view_pin(&self, source: &str, pin: &str) -> Option<ExprValue> {
        let k = self
            .local_index(source)
            .filter(|&k| self.is_scroll_view(k))?;
        if pin.eq_ignore_ascii_case("ScrollBarVert") {
            let more = self.scroll_view_content_height(k) > self.nodes[k].rect.h;
            Some(ExprValue::Int(i64::from(more)))
        } else if pin.eq_ignore_ascii_case("ScrollBarHorz") {
            Some(ExprValue::Int(0))
        } else {
            None
        }
    }

    /// Was die senkrechte `ScrollBar` `i` bewegt: eine Playlist (`Playlist.Viewport`) oder eine
    /// Ansicht (`Ansicht.ScrollBarVert` → `Action`).
    pub(in crate::form) fn scrollbar_target(&self, i: usize) -> Option<ScrollTarget> {
        if let Some(list) = self.scrollbar_list(i) {
            return Some(ScrollTarget::Playlist(list));
        }
        let n = &self.nodes[i];
        if n.kind != NodeKind::Control || !n.class.eq_ignore_ascii_case("ScrollBar") {
            return None;
        }
        if props::value(&n.properties, "Orientation")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("oHorizontal"))
        {
            return None;
        }
        let view = n.bindings.iter().find_map(|b| {
            (b.target_pin.eq_ignore_ascii_case("Action")
                && b.source_pin.trim().eq_ignore_ascii_case("ScrollBarVert"))
            .then(|| self.local_index(b.source.trim()))
            .flatten()
            .filter(|&k| self.is_scroll_view(k))
            .map(ScrollTarget::View)
        });
        view.or_else(|| {
            n.bindings.iter().find_map(|b| {
                let pin = b.source_pin.trim();
                (b.target_pin.eq_ignore_ascii_case("Action")
                    && ["Viewport", "Scrolling", "ScrollBarVert"]
                        .iter()
                        .any(|p| pin.eq_ignore_ascii_case(p)))
                .then(|| self.local_index(b.source.trim()))
                .flatten()
                .filter(|&k| self.is_library_list(k))
                .map(ScrollTarget::Library)
            })
        })
    }

    /// (Inhaltshöhe, Seitenhöhe, Lage) des Ziels einer Leiste.
    fn target_metrics(&self, t: ScrollTarget) -> (i32, i32, i32) {
        match t {
            ScrollTarget::Playlist(list) => (
                self.playlist_rows(list).1,
                self.nodes[list].rect.h,
                self.playlist_scroll_offset(list),
            ),
            ScrollTarget::View(v) => (
                self.scroll_view_content_height(v),
                self.nodes[v].rect.h,
                self.scroll_view_offset(v),
            ),
            // in Zeilen mal Abstand, damit der Schieber wie sonst in Pixeln rechnet
            ScrollTarget::Library(k) => self
                .library_list_metrics(k)
                .map_or((0, 0, 0), |(len, vis, first, p)| {
                    (len * p, vis * p, first * p)
                }),
        }
    }

    fn target_scroll_to(&mut self, t: ScrollTarget, pos: i32) -> bool {
        match t {
            ScrollTarget::Playlist(list) => self.playlist_scroll_to(list, pos),
            ScrollTarget::View(v) => self.set_scroll_view_offset(v, pos),
            ScrollTarget::Library(k) => self.library_scroll_to_px(k, pos),
        }
    }

    /// Bibliotheksliste `k` auf Pixel-Lage `pos` (Zeile = gerundet) blättern lassen: Wunsch an
    /// den Player ([`Form::take_library_scroll`]).
    fn library_scroll_to_px(&mut self, k: usize, pos: i32) -> bool {
        let Some((len, vis, first, pitch)) = self.library_list_metrics(k) else {
            return false;
        };
        let row = ((pos + pitch / 2) / pitch).clamp(0, (len - vis).max(0));
        if row == first {
            return false;
        }
        let table = self.nodes[k]
            .link
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case("MLTable"));
        self.library_scroll = Some((table, row as usize));
        true
    }

    /// Lage einer senkrechten Bildlaufleiste (§7.13): Bahn zwischen den Knöpfen (absolut) und
    /// Schieber (Anfang absolut, Länge), falls es etwas zu blättern gibt.
    pub(in crate::form) fn scrollbar_geometry(&self, i: usize) -> Option<ScrollGeometry> {
        let target = self.scrollbar_target(i)?;
        let r = self.nodes[i].rect;
        let frame_h = |p: &str| {
            self.texture_prop(i, p)
                .and_then(|t| self.image_named(&t.image))
                .and_then(|img| img.frame_rect(0))
                .map_or(0, |f| f.height as i32)
        };
        let track = (
            r.y + frame_h("SkinButtonUp"),
            r.bottom() - frame_h("SkinButtonDown"),
        );
        let min = frame_h("SkinThumb");
        let (content, page, pos) = self.target_metrics(target);
        let thumb = thumb_of(content, page, pos, track.1 - track.0, min)
            .map(|(at, len)| (track.0 + at, len));
        Some(ScrollGeometry {
            target,
            track,
            thumb,
        })
    }

    /// Druck auf eine Bildlaufleiste bei `y`. `None` = keine solche Leiste; sonst (neu
    /// zeichnen, Griffpunkt im Schieber, falls jetzt gezogen wird).
    /// - Pfeilknöpfe: eine Zeile (Playlist: eine Zeile der Liste; Ansicht: Zeilenhöhe).
    /// - Playlist (Vorschlag nach `Slider`-Regeln, Rückfrage 158): Schiebermitte unter die
    ///   Maus, danach Ziehen.
    /// - Ansicht (W4, Rückfrage 228): auf dem Schieber Ziehen mit festem Griffpunkt, in der
    ///   Bahn davor/dahinter eine Seite.
    pub(in crate::form) fn scrollbar_press(
        &mut self,
        i: usize,
        y: i32,
    ) -> Option<(bool, Option<i32>)> {
        let g = self.scrollbar_geometry(i)?;
        let up = y < g.track.0;
        if up || y >= g.track.1 {
            let changed = match g.target {
                ScrollTarget::Playlist(list) => {
                    self.playlist_scroll(list, if up { 1.0 } else { -1.0 })
                }
                ScrollTarget::View(v) => {
                    let line = self.scroll_view_line(v);
                    self.scroll_view_by(v, if up { -line } else { line })
                }
                ScrollTarget::Library(k) => {
                    let (_, _, pos) = self.target_metrics(g.target);
                    let pitch = self.library_list_metrics(k).map_or(1, |m| m.3);
                    self.library_scroll_to_px(k, pos + if up { -pitch } else { pitch })
                }
            };
            return Some((changed, None));
        }
        let Some((top, len)) = g.thumb else {
            return Some((false, None));
        };
        match g.target {
            ScrollTarget::Playlist(_) => Some((self.scrollbar_drag(i, y, len / 2), Some(len / 2))),
            ScrollTarget::View(v) => {
                if (top..top + len).contains(&y) {
                    return Some((false, Some(y - top)));
                }
                let page = self.nodes[v].rect.h.max(1);
                let changed = self.scroll_view_by(v, if y < top { -page } else { page });
                Some((changed, None))
            }
            // wie eine Ansicht: Schieber mit Griffpunkt, Bahn eine Seite
            ScrollTarget::Library(k) => {
                if (top..top + len).contains(&y) {
                    return Some((false, Some(y - top)));
                }
                let (_, page, pos) = self.target_metrics(g.target);
                let to = pos + if y < top { -page } else { page };
                Some((self.library_scroll_to_px(k, to), None))
            }
        }
    }

    /// Ziehen des Schiebers (`ui-behaviour.md` §2.3): der Punkt `grab` des Schiebers folgt
    /// der Maus, Bildlauf anteilig.
    pub(in crate::form) fn scrollbar_drag(&mut self, i: usize, y: i32, grab: i32) -> bool {
        let Some(g) = self.scrollbar_geometry(i) else {
            return false;
        };
        let Some((_, len)) = g.thumb else {
            return false;
        };
        let free = g.track.1 - g.track.0 - len;
        let (content, page, _) = self.target_metrics(g.target);
        let max = (content - page).max(0);
        if free <= 0 || max == 0 {
            return false;
        }
        let pos = (y - grab - g.track.0).clamp(0, free);
        let scroll =
            ((i64::from(pos) * i64::from(max) + i64::from(free) / 2) / i64::from(free)) as i32;
        self.target_scroll_to(g.target, scroll)
    }
}
