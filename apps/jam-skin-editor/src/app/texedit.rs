//! Textur-Editor im Fenster (Z4): ersetzt in der Ressourcenansicht die Vorschau durch Bild mit
//! Zoom (1–16×, Raster ab 4×) über dem Schachbrett, Einzelbilder mit Vorschau, Ränder als
//! ziehbare Linien, Vorschau in mehreren Zielgrößen (Zeichenroutine der Engine), DPI-Varianten,
//! Animation, Pipette und Maße eines Bereichs. Die Einstellungen stehen als Zeilen im Inspektor
//! und werden mit den Editoren aus Z2 geändert; jede Änderung ist ein Schritt des Verlaufs.

use jam_render::window::{Key, PointerButton, PointerEvent, Reaction};
use jam_render::{Pargb, Rect, Surface};
use jam_skin_format::image::SkinImage;
use jam_skin_format::ResourceKind;

use super::{redraw, Areas, Editor, Focus, InspLine, Tab, ROW_H};
use crate::edit::{PropKey, Step};
use crate::i18n::{tr, trf};
use crate::inspect::{Default as Dflt, EditKind, Kind, Row};
use crate::tex::{self, Field, TexSettings};
use crate::ui;

/// Höhe der Werkzeugleiste über dem Bild.
const BAR_H: i32 = 56;
/// Höhe des Streifens mit Einzelbildern und Zielgrößen.
const STRIP_H: i32 = 150;
/// Größte Kachel eines Einzelbilds im Streifen.
const THUMB: i32 = 48;
/// Abstand des Bilds vom Rand der Ansicht.
const PAD: i32 = 12;
/// Fangbereich der Randlinien (Bildschirmpixel).
const GRAB: i32 = 3;
/// Bildwechsel ohne `AnimationInterval` (Vorgabe aus `skin-editor-properties.md`).
pub const DEFAULT_INTERVAL: u32 = 100;
/// Schlüssel der Zeilen im Inspektor.
const KEY_TEX: &str = "@tex";
const KEY_VIEW: &str = "@view";

/// Ziehen im Bild.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TexDrag {
    /// Randlinie 0 = links, 1 = oben, 2 = rechts, 3 = unten
    Margin(usize),
    /// Bereich aufziehen ab Bildpixel
    Area(u32, u32),
}

/// Zustand des Textur-Editors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexView {
    /// Bild, auf das sich Auswahl, Pipette und Bereich beziehen (Index in `Skin::resources`)
    pub res: Option<usize>,
    pub zoom: u32,
    pub frame: u32,
    /// Zielgröße der frei einstellbaren Vorschau (logische Pixel bei 96 dpi; 0 = automatisch)
    pub target: (u32, u32),
    pub scroll: (i32, i32),
    pub drag: Option<TexDrag>,
    /// Pipette: Bildpixel
    pub pick: Option<(u32, u32)>,
    /// gewählter Bereich (x, y, w, h) in Bildpixeln
    pub area: Option<(u32, u32, u32, u32)>,
    pub playing: bool,
    /// laufendes Einzelbild der Animation
    pub anim: u32,
}

impl Default for TexView {
    fn default() -> Self {
        TexView {
            res: None,
            zoom: 4,
            frame: 0,
            target: (0, 0),
            scroll: (0, 0),
            drag: None,
            pick: None,
            area: None,
            playing: false,
            anim: 0,
        }
    }
}

/// Flächen des Textur-Editors.
#[derive(Debug, Clone, Default)]
pub struct TexRects {
    pub zoom_out: Rect,
    pub zoom_in: Rect,
    pub zoom_label: Rect,
    pub dpi: Vec<(u32, Rect)>,
    pub prev: Rect,
    pub next: Rect,
    pub frame_label: Rect,
    pub play: Rect,
    pub view: Rect,
    pub frames: Vec<(u32, Rect)>,
    /// Vorschau in Zielgröße (Breite, Höhe, Fläche)
    pub previews: Vec<(u32, u32, Rect)>,
}

fn tex_key(f: &str) -> PropKey {
    PropKey {
        names: vec![KEY_TEX.into(), f.into()],
        attr: "value".into(),
    }
}

/// Gehört der Schlüssel zum Textur-Editor? (`Some(true)` Textur, `Some(false)` Ansicht)
pub fn tex_key_kind(k: &PropKey) -> Option<bool> {
    match k.names.first().map(String::as_str) {
        Some(KEY_TEX) => Some(true),
        Some(KEY_VIEW) => Some(false),
        _ => None,
    }
}

impl Editor {
    /// Bild des Textur-Editors (Index in `Skin::resources`): die gewählte Bildressource bzw. die
    /// 96-dpi-Variante eines gewählten Bildsatzes.
    pub(super) fn tex_res(&self) -> Option<usize> {
        self.tex.as_ref()?;
        if self.tab != Tab::Resources {
            return None;
        }
        let m = self.model.as_ref()?;
        let e = m.resources.get(self.res_selected?)?;
        match e.kind {
            ResourceKind::Image => Some(e.index),
            ResourceKind::ImageSet => {
                let (_, d) =
                    jam_skin_format::xml::read_any(&m.skin.resources[e.index].data).ok()?;
                let set = jam_skin_format::xml::ImageSet::from_element(&d.into_single_root().ok()?)
                    .ok()?;
                let v = set.select(96)?;
                m.skin.resources.iter().position(|r| {
                    r.kind == ResourceKind::Image && r.name.eq_ignore_ascii_case(&v.image)
                })
            }
            _ => None,
        }
    }

    fn tex_image(&self) -> Option<(usize, SkinImage)> {
        let i = self.tex_res()?;
        let m = self.model.as_ref()?;
        Some((i, tex::image_at(&m.skin, i).ok()?))
    }

    /// Kann die gewählte Ressource im Textur-Editor geöffnet werden?
    pub(super) fn tex_possible(&self) -> bool {
        let m = match &self.model {
            Some(m) if self.tab == Tab::Resources => m,
            _ => return false,
        };
        self.res_selected
            .and_then(|k| m.resources.get(k))
            .is_some_and(|e| matches!(e.kind, ResourceKind::Image | ResourceKind::ImageSet))
    }

    /// Textur-Editor öffnen bzw. schließen.
    pub(super) fn toggle_tex(&mut self) {
        if self.tex.is_some() {
            self.tex = None;
        } else if self.tex_possible() {
            self.tex = Some(TexView::default());
            self.tex_sync();
            self.insp_sel = None;
            self.insp_scroll = 0;
        }
    }

    /// Bei geänderter Auswahl: Einzelbild, Pipette und Bereich zurücksetzen.
    pub(super) fn tex_sync(&mut self) {
        let res = self.tex_res();
        let n = self.tex_image().map_or(1, |(_, img)| img.frame_count());
        let Some(t) = &mut self.tex else { return };
        if t.res != res {
            t.res = res;
            t.pick = None;
            t.area = None;
            t.drag = None;
            t.scroll = (0, 0);
            t.anim = 0;
        }
        t.frame = t.frame.min(n - 1);
        t.anim = t.anim.min(n - 1);
    }

    /// Zeilen der rechten Spalte im Textur-Editor.
    pub(super) fn tex_lines(&self) -> Vec<InspLine> {
        let mut out = Vec::new();
        let (Some((idx, img)), Some(m), Some(t)) = (self.tex_image(), &self.model, &self.tex)
        else {
            out.push(InspLine::Text(String::new(), tr("tex.none").into()));
            return out;
        };
        let s = TexSettings::of(&img);
        let name = &m.skin.resources[idx].name;
        out.push(InspLine::Title(trf(
            "tex.title",
            &[("name", name), ("dpi", &s.xdpi.to_string())],
        )));
        let (fw, fh) = s.frame_size();
        out.push(InspLine::Text(
            tr("tex.size").into(),
            format!(
                "{} × {} · {} {fw} × {fh}",
                s.width,
                s.height,
                tr("tex.frame_size")
            ),
        ));
        let row = |f: Field| {
            let (kind, edit) = match f {
                Field::Frames => (Kind::Number, EditKind::Number),
                Field::Margins | Field::Offsets | Field::TileAreas => {
                    (Kind::List, EditKind::List(f.labels()))
                }
                _ => (
                    Kind::Enum,
                    EditKind::Enum(f.options().iter().map(|o| (*o).to_owned()).collect()),
                ),
            };
            InspLine::Prop(Row {
                name: f.name().into(),
                level: 0,
                kind,
                value: Some(f.value(&s)),
                // Vorgabe = Werte eines neu angelegten Bilds (Schreibregel, skin-image-formats)
                default: Dflt::Known {
                    text: f.value(&TexSettings::new_image()),
                    comparable: true,
                    ocr: false,
                },
                deviates: f.value(&s) != f.value(&TexSettings::new_image()),
                key: Some(tex_key(f.name())),
                edit: Some(edit),
                resettable: false,
            })
        };
        out.push(InspLine::Title(tr("tex.frames").into()));
        out.push(row(Field::Frames));
        out.push(row(Field::Orientation));
        out.push(InspLine::Title(tr("tex.sizing").into()));
        out.push(row(Field::Stretch));
        out.push(row(Field::SizeMode));
        out.push(row(Field::Margins));
        out.push(row(Field::TileDirection));
        out.push(row(Field::TileAreas));
        out.push(row(Field::Offsets));
        // Vorschau-Größe (nicht im Skin, kein Schritt)
        let (tw, th) = self.tex_target(&s);
        out.push(InspLine::Title(tr("tex.preview").into()));
        out.push(InspLine::Prop(Row {
            name: "Preview.Size".into(),
            level: 0,
            kind: Kind::List,
            value: Some(format!("{tw},{th}")),
            default: Dflt::Unknown,
            deviates: false,
            key: Some(PropKey {
                names: vec![KEY_VIEW.into(), "Preview.Size".into()],
                attr: "value".into(),
            }),
            edit: Some(EditKind::List(vec!["lbl.width", "lbl.height"])),
            resettable: false,
        }));
        // DPI-Varianten
        out.push(InspLine::Title(tr("tex.dpi").into()));
        for v in tex::variants(&m.skin, idx) {
            let state = match v.index {
                Some(_) if v.index == Some(idx) => tr("tex.dpi_shown"),
                Some(_) => tr("tex.dpi_present"),
                None => tr("tex.dpi_missing"),
            };
            out.push(InspLine::Text(
                format!("{} dpi", v.dpi),
                format!("{} – {state}", v.name),
            ));
        }
        // Animation
        let n = img.frame_count();
        if n > 1 {
            let text = match tex::animation_interval(&m.skin, name) {
                Some(ms) => trf("tex.anim_from", &[("ms", &ms.to_string())]),
                None => trf("tex.anim_default", &[("ms", &DEFAULT_INTERVAL.to_string())]),
            };
            out.push(InspLine::Text(tr("tex.anim").into(), text));
        }
        // Hilfen
        if let Some((x, y)) = t.pick {
            let c =
                tex::pixel_argb(&img, x, y).map_or_else(|| "–".to_owned(), |c| format!("#{c:08X}"));
            out.push(InspLine::Text(
                tr("tex.pick").into(),
                format!("{x}, {y} · {c}"),
            ));
        }
        if let Some((x, y, w, h)) = t.area {
            out.push(InspLine::Text(
                tr("tex.area").into(),
                format!("{x}, {y} · {w} × {h}"),
            ));
        }
        out
    }

    /// Zielgröße der frei einstellbaren Vorschau (automatisch: 3 × Breite, 2 × Höhe eines
    /// Einzelbilds), in Pixeln der gezeigten Variante.
    fn tex_target(&self, s: &TexSettings) -> (u32, u32) {
        let (fw, fh) = s.frame_size();
        let t = self.tex.as_ref().map_or((0, 0), |t| t.target);
        if t == (0, 0) {
            (fw.max(1) * 3, fh.max(1) * 2)
        } else {
            let k = u32::from(s.xdpi.max(1));
            ((t.0 * k).div_ceil(96).max(1), (t.1 * k).div_ceil(96).max(1))
        }
    }

    /// Editor-Ergebnis einer Textur-Zeile übernehmen (Schritt, je Feld zusammengefasst).
    pub(super) fn apply_tex(
        &mut self,
        key: &PropKey,
        value: &str,
        label: &str,
    ) -> Result<(), String> {
        let name = key.names.get(1).cloned().unwrap_or_default();
        if tex_key_kind(key) == Some(false) {
            let v: Vec<u32> = value
                .split(',')
                .map(|p| p.trim().parse::<u32>())
                .collect::<Result<_, _>>()
                .map_err(|_| tr("err.tex_numbers").to_owned())?;
            if v.len() != 2 || v[0] == 0 || v[1] == 0 || v[0] > 4096 || v[1] > 4096 {
                return Err(tr("err.tex_target").to_owned());
            }
            let k = self
                .tex_image()
                .map_or(96, |(_, i)| u32::from(i.xdpi.unwrap_or(96).max(1)));
            if let Some(t) = &mut self.tex {
                // als logische Größe (96 dpi) merken
                t.target = (
                    (v[0] * 96).div_ceil(k).max(1),
                    (v[1] * 96).div_ceil(k).max(1),
                );
            }
            return Ok(());
        }
        let f = Field::from_name(&name).ok_or("")?;
        let idx = self.tex_res().ok_or("")?;
        let m = self.model.as_ref().ok_or("")?;
        let changes = tex::set_field(&m.skin, idx, f, value)?;
        if changes.is_empty() {
            return Ok(());
        }
        let merge = format!("tex|{idx}|{name}");
        let sel = self.sel_key();
        self.push(
            Step::new(trf("step.tex", &[("name", label)]), changes).merging(merge),
            sel,
        );
        self.tex_sync();
        Ok(())
    }

    // ---------- Flächen ----------

    pub(super) fn tex_rects(&self) -> TexRects {
        let a = Areas::of(self.size);
        let p = a.preview;
        let mut r = TexRects::default();
        // zwei Zeilen: Zoom und DPI; Einzelbild und Animation
        let (mut x, mut y) = (p.x + 6, p.y + 4);
        let mut next = |w: i32, row2: bool| {
            if row2 && y == p.y + 4 {
                x = p.x + 6;
                y = p.y + 30;
            }
            let b = Rect::new(x, y, w, 22);
            x += w + 4;
            b
        };
        r.zoom_out = next(24, false);
        r.zoom_label = next(44, false);
        r.zoom_in = next(24, false);
        let _ = next(6, false);
        for d in tex::DPIS {
            r.dpi.push((d, next(40, false)));
        }
        r.prev = next(24, true);
        r.frame_label = next(56, true);
        r.next = next(24, true);
        let _ = next(6, true);
        r.play = next(84, true);
        r.view = Rect::new(
            p.x + 1,
            p.y + BAR_H,
            p.w - 2,
            (p.h - BAR_H - STRIP_H).max(20),
        );
        let strip_y = r.view.bottom() + 4;
        if let Some((_, img)) = self.tex_image() {
            let s = TexSettings::of(&img);
            let (fw, fh) = s.frame_size();
            let k = (THUMB / fw.max(1) as i32)
                .min(THUMB / fh.max(1) as i32)
                .clamp(1, 4);
            let (tw, th) = (
                (fw as i32 * k).clamp(4, THUMB),
                (fh as i32 * k).clamp(4, THUMB),
            );
            let mut fx = p.x + 8;
            for f in 0..img.frame_count().min(64) {
                if fx + tw > p.right() - 8 {
                    break;
                }
                r.frames.push((f, Rect::new(fx, strip_y + 4, tw, th)));
                fx += tw + 6;
            }
            let py = strip_y + THUMB + 14;
            let ph = p.bottom() - py - 4;
            let (gw, gh) = self.tex_target(&s);
            let mut px = p.x + 8;
            for (w, h) in [(fw, fh), (fw * 2, fh), (fw, fh * 2), (gw, gh)] {
                let (w, h) = (w.max(1), h.max(1));
                let rect = Rect::new(px, py, w as i32, h as i32);
                if px > p.right() - 8 || ph <= 0 {
                    break;
                }
                r.previews.push((w, h, rect));
                px += w as i32 + 12;
            }
        }
        r
    }

    /// Ursprung des Bilds im Fenster.
    fn tex_origin(&self) -> (i32, i32) {
        let r = self.tex_rects();
        let s = self.tex.as_ref().map_or((0, 0), |t| t.scroll);
        (r.view.x + PAD - s.0, r.view.y + PAD - s.1)
    }

    /// Bildpixel unter dem Fensterpunkt.
    fn tex_pixel_at(&self, x: i32, y: i32, img: &SkinImage) -> Option<(u32, u32)> {
        let z = self.tex.as_ref()?.zoom as i32;
        let (ox, oy) = self.tex_origin();
        let (px, py) = ((x - ox).div_euclid(z), (y - oy).div_euclid(z));
        (px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height())
            .then_some((px as u32, py as u32))
    }

    /// Lage der Randlinien des gewählten Einzelbilds (Fensterkoordinaten): x links, y oben,
    /// x rechts, y unten.
    fn tex_margin_lines(&self, img: &SkinImage) -> Option<[i32; 4]> {
        let t = self.tex.as_ref()?;
        let fr = img.frame_rect(t.frame)?;
        let m = img.margins();
        let z = t.zoom as i32;
        let (ox, oy) = self.tex_origin();
        Some([
            ox + (fr.x + m.left) as i32 * z,
            oy + (fr.y + m.top) as i32 * z,
            ox + (fr.x + fr.width) as i32 * z - m.right as i32 * z,
            oy + (fr.y + fr.height) as i32 * z - m.bottom as i32 * z,
        ])
    }

    // ---------- Bedienung ----------

    pub(super) fn tex_zoom(&mut self, up: bool) {
        if let Some(t) = &mut self.tex {
            t.zoom = if up {
                (t.zoom * 2).min(16)
            } else {
                (t.zoom / 2).max(1)
            };
        }
    }

    pub(super) fn tex_frame_step(&mut self, delta: i32) {
        let n = self.tex_image().map_or(1, |(_, i)| i.frame_count());
        if let Some(t) = &mut self.tex {
            t.frame = (t.frame as i32 + delta).rem_euclid(n as i32) as u32;
        }
    }

    pub(super) fn tex_play(&mut self) {
        let n = self.tex_image().map_or(1, |(_, i)| i.frame_count());
        if let Some(t) = &mut self.tex {
            t.playing = !t.playing && n > 1;
            t.anim = t.frame;
        }
    }

    /// Takt der Animation, wenn sie läuft.
    pub(super) fn tex_interval(&self) -> Option<u32> {
        let t = self.tex.as_ref()?;
        if !t.playing {
            return None;
        }
        let (idx, _) = self.tex_image()?;
        let m = self.model.as_ref()?;
        Some(
            tex::animation_interval(&m.skin, &m.skin.resources[idx].name)
                .unwrap_or(DEFAULT_INTERVAL),
        )
    }

    /// Nächstes Bild der Animation.
    pub(super) fn tex_tick(&mut self) -> bool {
        let n = self.tex_image().map_or(1, |(_, i)| i.frame_count());
        match &mut self.tex {
            Some(t) if t.playing => {
                t.anim = (t.anim + 1) % n.max(1);
                true
            }
            _ => false,
        }
    }

    /// DPI-Variante zeigen; fehlt sie, Bilddatei für sie wählen.
    pub(super) fn tex_dpi(&mut self, dpi: u32) {
        let Some(idx) = self.tex_res() else { return };
        let Some(m) = &self.model else { return };
        let vars = tex::variants(&m.skin, idx);
        let Some(v) = vars.iter().find(|v| v.dpi == dpi) else {
            return;
        };
        match v.index {
            Some(i) => {
                let name = m.skin.resources[i].name.clone();
                self.select_res(1, &name);
                self.tex_sync();
            }
            None => self.start_variant_import(idx, dpi),
        }
    }

    /// Variante aus Datei importieren (ein Schritt) und zeigen.
    pub fn import_variant_file(&mut self, idx: usize, dpi: u32, path: &std::path::Path) {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let r = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|d| {
                let m = self.model.as_ref().ok_or_else(String::new)?;
                tex::import_variant(&m.skin, idx, dpi, &file, &d)
            });
        match r {
            Ok((changes, name)) => {
                let sel = self.sel_key();
                self.push(
                    Step::new(trf("step.tex_variant", &[("name", &name)]), changes),
                    sel,
                );
                self.select_res(1, &name);
                self.tex_sync();
                self.info = Some(trf(
                    "info.variant",
                    &[("name", &name), ("dpi", &dpi.to_string())],
                ));
            }
            Err(e) => self.message = Some(format!("{file}: {e}")),
        }
    }

    pub(super) fn tex_pointer(&mut self, ev: PointerEvent) -> Reaction {
        let Some((_, img)) = self.tex_image() else {
            return Reaction::default();
        };
        let r = self.tex_rects();
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                self.close_editor(true);
                self.focus = Focus::List;
                if r.zoom_out.contains(x, y) {
                    self.tex_zoom(false);
                } else if r.zoom_in.contains(x, y) {
                    self.tex_zoom(true);
                } else if let Some((d, _)) = r.dpi.iter().find(|(_, b)| b.contains(x, y)) {
                    self.tex_dpi(*d);
                } else if r.prev.contains(x, y) {
                    self.tex_frame_step(-1);
                } else if r.next.contains(x, y) {
                    self.tex_frame_step(1);
                } else if r.play.contains(x, y) {
                    self.tex_play();
                } else if let Some((f, _)) = r.frames.iter().find(|(_, b)| b.contains(x, y)) {
                    if let Some(t) = &mut self.tex {
                        t.frame = *f;
                    }
                } else if r.view.contains(x, y) {
                    // Randlinie greifen, sonst Pipette und Bereich
                    let grab = self.tex_margin_lines(&img).and_then(|l| {
                        let d = [
                            (x - l[0]).abs(),
                            (y - l[1]).abs(),
                            (x - l[2]).abs(),
                            (y - l[3]).abs(),
                        ];
                        (0..4).filter(|&i| d[i] <= GRAB).min_by_key(|&i| d[i])
                    });
                    let px = self.tex_pixel_at(x, y, &img);
                    if let Some(t) = &mut self.tex {
                        match (grab, px) {
                            (Some(side), _) => t.drag = Some(TexDrag::Margin(side)),
                            (None, Some((px, py))) => {
                                t.pick = Some((px, py));
                                t.area = None;
                                t.drag = Some(TexDrag::Area(px, py));
                            }
                            _ => {}
                        }
                    }
                }
                redraw()
            }
            PointerEvent::Moved(x, y) => {
                let Some(drag) = self.tex.as_ref().and_then(|t| t.drag.clone()) else {
                    return Reaction::default();
                };
                match drag {
                    TexDrag::Area(ax, ay) => {
                        let z = self.tex.as_ref().map_or(1, |t| t.zoom) as i32;
                        let (ox, oy) = self.tex_origin();
                        let clampx = |v: i32| v.clamp(0, img.width() as i32 - 1) as u32;
                        let clampy = |v: i32| v.clamp(0, img.height() as i32 - 1) as u32;
                        let (bx, by) = (
                            clampx((x - ox).div_euclid(z)),
                            clampy((y - oy).div_euclid(z)),
                        );
                        let (x0, x1) = (ax.min(bx), ax.max(bx));
                        let (y0, y1) = (ay.min(by), ay.max(by));
                        if let Some(t) = &mut self.tex {
                            t.area = Some((x0, y0, x1 - x0 + 1, y1 - y0 + 1));
                        }
                    }
                    TexDrag::Margin(side) => {
                        let (Some(t), Some(fr)) = (
                            self.tex.as_ref(),
                            self.tex.as_ref().and_then(|t| img.frame_rect(t.frame)),
                        ) else {
                            return Reaction::default();
                        };
                        let z = t.zoom as i32;
                        let (ox, oy) = self.tex_origin();
                        let (ix, iy) = (
                            (x - ox + z / 2).div_euclid(z),
                            (y - oy + z / 2).div_euclid(z),
                        );
                        let m = img.margins();
                        let mut v = [m.left as i32, m.top as i32, m.right as i32, m.bottom as i32];
                        let (fx, fy, fw, fh) =
                            (fr.x as i32, fr.y as i32, fr.width as i32, fr.height as i32);
                        match side {
                            0 => v[0] = (ix - fx).clamp(0, fw - v[2]),
                            1 => v[1] = (iy - fy).clamp(0, fh - v[3]),
                            2 => v[2] = (fx + fw - ix).clamp(0, fw - v[0]),
                            _ => v[3] = (fy + fh - iy).clamp(0, fh - v[1]),
                        }
                        let value = format!("{},{},{},{}", v[0], v[1], v[2], v[3]);
                        if let Err(e) = self.apply_tex(
                            &tex_key(Field::Margins.name()),
                            &value,
                            Field::Margins.name(),
                        ) {
                            self.message = Some(e);
                        }
                    }
                }
                redraw()
            }
            PointerEvent::Released(_, _, PointerButton::Left) => {
                if let Some(t) = &mut self.tex {
                    if t.drag.take().is_some() {
                        self.history.seal();
                        return redraw();
                    }
                }
                Reaction::default()
            }
            PointerEvent::Wheel(_, _, d) => {
                let step = if d > 0.0 { -24 } else { 24 };
                if self.mods.ctrl {
                    self.tex_zoom(d > 0.0);
                } else if let Some(t) = &mut self.tex {
                    if self.mods.shift {
                        t.scroll.0 = (t.scroll.0 + step).max(0);
                    } else {
                        t.scroll.1 = (t.scroll.1 + step).max(0);
                    }
                }
                redraw()
            }
            _ => Reaction::default(),
        }
    }

    /// Tasten im Textur-Editor (Liste fokussiert); `None` = nicht behandelt.
    pub(super) fn tex_key(&mut self, k: Option<Key>) -> Option<Reaction> {
        self.tex.as_ref()?;
        if self.mods.ctrl {
            match k {
                Some(Key::Char('+')) | Some(Key::Char('=')) => self.tex_zoom(true),
                Some(Key::Char('-')) => self.tex_zoom(false),
                Some(Key::Char('p')) | Some(Key::Char('P')) => self.tex_play(),
                _ => return None,
            }
            return Some(redraw());
        }
        if self.mods.alt {
            match k {
                Some(Key::Left) => self.tex_frame_step(-1),
                Some(Key::Right) => self.tex_frame_step(1),
                _ => return None,
            }
            return Some(redraw());
        }
        match k {
            Some(Key::Escape) if self.res_filter.is_empty() => self.tex = None,
            _ => return None,
        }
        Some(redraw())
    }

    // ---------- Zeichnen ----------

    pub(super) fn draw_tex(&self, s: &mut Surface) {
        let c = &self.palette;
        let look = &self.look;
        let a = Areas::of(self.size);
        ui::fill(s, a.preview, c.field);
        let r = self.tex_rects();
        let Some(t) = &self.tex else { return };
        let Some((idx, img)) = self.tex_image() else {
            ui::draw_colored(
                s,
                look,
                tr("tex.none"),
                Rect::new(a.preview.x + 10, a.preview.y + 10, a.preview.w - 20, ROW_H),
                c.dim,
                false,
            );
            return;
        };
        let m = self.model.as_ref().expect("Modell");
        // Werkzeugleiste
        ui::button(s, look, c, r.zoom_out, "-", false);
        ui::button(s, look, c, r.zoom_in, "+", false);
        let st = ui::style(look, false);
        let mut cst = st.clone();
        cst.halign = jam_skin_engine::text::HAlign::Center;
        ui::draw_text(s, look, &cst, &format!("{}×", t.zoom), r.zoom_label);
        let vars = tex::variants(&m.skin, idx);
        for (d, b) in &r.dpi {
            let v = vars.iter().find(|v| v.dpi == *d);
            let shown = v.is_some_and(|v| v.index == Some(idx));
            ui::button(s, look, c, *b, &d.to_string(), shown);
            if v.is_some_and(|v| v.index.is_none()) {
                // fehlende Variante: durchgestrichen
                ui::fill(s, Rect::new(b.x + 6, b.y + b.h / 2, b.w - 12, 1), c.error);
            }
        }
        ui::button(s, look, c, r.prev, "<", false);
        ui::button(s, look, c, r.next, ">", false);
        let n = img.frame_count();
        let shown_frame = if t.playing { t.anim } else { t.frame };
        ui::draw_text(
            s,
            look,
            &cst,
            &format!("{} / {n}", shown_frame + 1),
            r.frame_label,
        );
        ui::button(
            s,
            look,
            c,
            r.play,
            tr(if t.playing { "tex.stop" } else { "tex.play" }),
            t.playing,
        );
        // Bild mit Zoom
        let v = r.view;
        ui::fill(s, v, c.bg);
        ui::outline(s, v, c.border);
        let clip = Rect::new(v.x + 1, v.y + 1, v.w - 2, v.h - 2);
        let (ox, oy) = self.tex_origin();
        let z = t.zoom as i32;
        let (iw, ih) = (img.width() as i32, img.height() as i32);
        let area = Rect::new(ox, oy, iw * z, ih * z).intersect(&clip);
        ui::fill_checker(s, area, (ox, oy));
        if let Some(px) = &img.pixels {
            let x0 = ((area.x - ox) / z).max(0);
            let y0 = ((area.y - oy) / z).max(0);
            let x1 = ((area.right() - ox + z - 1) / z).min(iw);
            let y1 = ((area.bottom() - oy + z - 1) / z).min(ih);
            for y in y0..y1 {
                for x in x0..x1 {
                    if let Some(p) = px.pixel(x as u32, y as u32) {
                        if p[3] > 0 {
                            s.fill_rect(Rect::new(ox + x * z, oy + y * z, z, z), Pargb(p), &clip);
                        }
                    }
                }
            }
            // Pixelraster ab 4×
            if z >= 4 {
                let grid = 0x30_00_00_00;
                for x in x0..=x1 {
                    s.fill_rect(
                        Rect::new(ox + x * z, area.y, 1, area.h),
                        Pargb::from_argb(grid),
                        &clip,
                    );
                }
                for y in y0..=y1 {
                    s.fill_rect(
                        Rect::new(area.x, oy + y * z, area.w, 1),
                        Pargb::from_argb(grid),
                        &clip,
                    );
                }
            }
        }
        // Grenzen der Einzelbilder
        for f in 0..n {
            if let Some(fr) = img.frame_rect(f) {
                let rr = Rect::new(
                    ox + fr.x as i32 * z,
                    oy + fr.y as i32 * z,
                    fr.width as i32 * z,
                    fr.height as i32 * z,
                );
                let col = if f == t.frame { c.select } else { c.border };
                ui::outline_clipped(s, rr, col, clip);
            }
        }
        // Ränder (gestrichelt wirkt bei 1 px nicht: Rahmenfarbe) bzw. Kachelbereiche
        if let (Some(l), Some(fr)) = (self.tex_margin_lines(&img), img.frame_rect(t.frame)) {
            let fx = ox + fr.x as i32 * z;
            let fy = oy + fr.y as i32 * z;
            let (fw, fh) = (fr.width as i32 * z, fr.height as i32 * z);
            let col = c.frame;
            let mm = img.margins();
            if !img.uses_tile_areas() {
                for (i, on) in [mm.left > 0, mm.top > 0, mm.right > 0, mm.bottom > 0]
                    .iter()
                    .enumerate()
                {
                    let dragging = matches!(t.drag, Some(TexDrag::Margin(k)) if k == i);
                    let w = if dragging { 2 } else { 1 };
                    let rect = if i % 2 == 0 {
                        Rect::new(l[i], fy, w, fh)
                    } else {
                        Rect::new(fx, l[i], fw, w)
                    };
                    if *on || dragging {
                        s.fill_rect(rect, Pargb::from_argb(col), &clip);
                    } else {
                        s.fill_rect(
                            rect,
                            Pargb::from_argb(0x80_00_00_00 | (col & 0xFF_FFFF)),
                            &clip,
                        );
                    }
                }
            } else if let Some(lay) = img.layout {
                let vert = lay.tile_direction == jam_skin_format::image::TileDirection::Vertical;
                for ar in lay.tile_areas.iter().filter(|a| a.length > 0) {
                    let rect = if vert {
                        Rect::new(fx, fy + ar.position * z, fw, ar.length * z)
                    } else {
                        Rect::new(fx + ar.position * z, fy, ar.length * z, fh)
                    };
                    s.fill_rect(
                        rect,
                        Pargb::from_argb(0x40_00_00_00 | (col & 0xFF_FFFF)),
                        &clip,
                    );
                    ui::outline_clipped(s, rect, col, clip);
                }
            }
        }
        // Bereich und Pipette
        if let Some((x, y, w, h)) = t.area {
            let rr = Rect::new(
                ox + x as i32 * z,
                oy + y as i32 * z,
                w as i32 * z,
                h as i32 * z,
            );
            ui::outline_clipped(s, rr, 0xFF00_80FF, clip);
        }
        if let Some((x, y)) = t.pick {
            let rr = Rect::new(ox + x as i32 * z - 1, oy + y as i32 * z - 1, z + 2, z + 2);
            ui::outline_clipped(s, rr, 0xFFFF_FFFF, clip);
            ui::outline_clipped(
                s,
                Rect::new(rr.x - 1, rr.y - 1, rr.w + 2, rr.h + 2),
                0xFF00_0000,
                clip,
            );
        }
        // Einzelbilder
        for (f, b) in &r.frames {
            ui::fill_checker(s, *b, (b.x, b.y));
            if let Some(fr) = img.frame_rect(*f) {
                if let Some(one) = tex::render(&img, *f, fr.width.max(1), fr.height.max(1), false) {
                    ui::blit_fit(s, &one, *b, 4);
                }
            }
            let col = if *f == shown_frame {
                c.select
            } else {
                c.border
            };
            ui::outline(s, Rect::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2), col);
        }
        // Zielgrößen
        for (w, h, b) in &r.previews {
            if let Some(p) = tex::render(&img, shown_frame, *w, *h, true) {
                ui::blit(s, &p, (b.x, b.y), a.preview);
            }
            ui::outline_clipped(
                s,
                Rect::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2),
                c.border,
                a.preview,
            );
        }
    }

    /// Zustand für den Testzugang.
    pub(super) fn tex_state(&self) -> String {
        let (Some(t), Some((idx, img)), Some(m)) = (&self.tex, self.tex_image(), &self.model)
        else {
            return if self.tex.is_some() {
                "tex=-\n".into()
            } else {
                String::new()
            };
        };
        let mut s = format!(
            "tex={}|zoom={}|frame={}|dpi={}|playing={}\n",
            m.skin.resources[idx].name,
            t.zoom,
            t.frame,
            img.xdpi.unwrap_or(96),
            t.playing
        );
        let r = self.tex_rects();
        if let Some((w, h, b)) = r.previews.last() {
            s.push_str(&format!("texpreview={}|{}|{w}|{h}\n", b.x, b.y));
        }
        let (ox, oy) = self.tex_origin();
        s.push_str(&format!("texorigin={ox}|{oy}\n"));
        s
    }
}
