//! Fenster der Skin-Oberfläche (U6, `docs/spec/ui-window.md` v0.2): Größe ändern über die
//! Griffzonen, abgelöste Playlist als eigenes Fenster, Speichern von Lage und Größe.
//!
//! - **Griffzone** ([`jam_render::dock::edge_hit`]): am sichtbaren Rand (erster mindestens
//!   halb deckender Pixel, Rückfrage 181) bis 4 px nach innen; Richtungen nach Mindest- und
//!   Höchstgröße des Formulars (gleich = fest, also `AllowResizeBy… = False` oder
//!   `SizeMinimal` = `SizeMaximal`). Ränder ohne erlaubte Richtung und der obere Rand
//!   verschieben das Fenster (Rückfrage 182).
//! - **Ablösen** (§3): Ziehen an einer freien Fläche des eingebetteten Formulars (erstes
//!   Formular in einem `LayoutDockSite` des Hauptformulars, meist `PlaylistFrame`) löst es als
//!   eigenes Fenster an derselben Stelle ab und verschiebt dieses, solange die Taste gedrückt
//!   bleibt; das Hauptfenster nimmt die Größe ohne das Formular an. Nur, wenn Fensterlagen
//!   steuerbar sind (X11). Hauptmenü „Playlist abdocken“/„Playlist andocken“ geht überall
//!   (unter Wayland legt die Fensterverwaltung die Lage fest). Schließt die Fensterverwaltung
//!   das abgelöste Fenster, wird es wieder angedockt (Rückfrage 183).
//! - **Speichern** (§4 des Auftrags): Lage und Größe des Hauptfensters, der abgelösten Playlist
//!   und des Equalizers sowie der Andockzustand ([`WindowLayout`]).

use jam_render::dock::{self, EdgeHit, Insets};
use jam_render::window::{ExtraSpec, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_session::state::{WindowGeom, WindowLayout};
use jam_skin_engine::{Form, VisualMode};

use super::{form_pointer, FormWindow};

/// Schlüssel des abgelösten Formulars für
/// [`jam_render::window::WindowContent::extra_windows`].
pub const PL_KEY: u64 = 2;

/// Das ablösbare Formular des Hauptfensters.
pub struct PlPane {
    /// Name des Formulars
    pub name: String,
    /// abgelöst (eigenes Fenster)
    pub open: bool,
    /// Lage (Bildschirm)
    pub pos: Option<(i32, i32)>,
    /// Größe des eigenen Fensters
    pub size: (u32, u32),
    /// Bildzähler
    pub generation: u64,
    /// durchsichtiger Rand des letzten Bilds
    pub insets: Insets,
    /// S2 (BUG-062): abgedockt, aber ausgeblendet (`PlaylistFrame.Visible`, Schließen-Knopf)
    pub hidden: bool,
    /// D0a/D0d: Platz, um den das Hauptfenster beim Abdocken kleiner wurde (Breite, Höhe);
    /// (0, 0), wenn ein Nachbarbereich den Platz übernahm. Andocken vergrößert um denselben
    /// Wert.
    pub detach_extent: Option<(u32, u32)>,
}

/// Ablösbares Formular: das erste in einem Dock-Bereich des Hauptformulars.
pub fn pane_of(form: &Form) -> Option<PlPane> {
    let name = form.docked_form_names().first()?.to_string();
    Some(PlPane {
        name,
        open: false,
        pos: None,
        size: (1, 1),
        generation: 0,
        insets: Insets::default(),
        hidden: false,
        detach_extent: None,
    })
}

/// Erlaubte Richtungen (Breite, Höhe) aus Mindest- und Höchstgröße.
pub fn allowed(min: (u32, u32), max: (Option<u32>, Option<u32>)) -> (bool, bool) {
    (
        max.0.is_none_or(|m| m > min.0),
        max.1.is_none_or(|m| m > min.1),
    )
}

/// Größe auf die Grenzen des Formulars `f` bringen.
pub(super) fn clamp_to(f: &Form, size: (u32, u32)) -> (u32, u32) {
    jam_render::window::clamp_size(size, f.min_size(), f.max_size())
}

impl FormWindow {
    /// Ist das eingebettete Formular abgelöst?
    pub fn playlist_detached(&self) -> bool {
        self.pl.as_ref().is_some_and(|p| p.open)
    }

    /// Kann ein Formular abgelöst bzw. angedockt werden?
    pub fn has_detachable(&self) -> bool {
        self.pl.is_some()
    }

    /// Formular, das die Tasten der Playlist erhält: das Hauptformular, sonst das abgelöste.
    pub(super) fn list_form(&self) -> &Form {
        if self.form.key_playlist_ui().is_none() {
            if let Some(f) = self
                .pl
                .as_ref()
                .filter(|p| p.open)
                .and_then(|p| self.form.undocked_form(&p.name))
            {
                return f;
            }
        }
        &self.form
    }

    /// Wie [`FormWindow::list_form`], veränderbar.
    pub(super) fn list_form_mut(&mut self) -> &mut Form {
        let detached = self.form.key_playlist_ui().is_none()
            && self
                .pl
                .as_ref()
                .filter(|p| p.open)
                .is_some_and(|p| self.form.undocked_form(&p.name).is_some());
        if detached {
            let name = self.pl.as_ref().map(|p| p.name.clone()).unwrap_or_default();
            if self.form.undocked_form(&name).is_some() {
                return self.form.undocked_form_mut(&name).expect("eben gefunden");
            }
        }
        &mut self.form
    }

    /// Formular ablösen: eigenes Fenster an der Stelle des Dock-Bereichs; mit `drag` folgt es
    /// der Maus. Das Hauptfenster nimmt die Größe ohne das Formular an.
    pub fn detach_playlist(&mut self, drag: bool) -> Reaction {
        let Some(name) = self.pl.as_ref().filter(|p| !p.open).map(|p| p.name.clone()) else {
            return Reaction::default();
        };
        let rect = self.form.docked_form_rect(&name);
        // S2/D0a (BUG-061): ACS4 und .jamps – das Hauptfenster verliert den Platz des Dock-Bereichs; liegt
        // ein Nachbarbereich daneben (D0d, BUG-074: M5), übernimmt er den Platz und das
        // Hauptfenster behält seine Größe
        let fold = self
            .fold_docks
            .then(|| {
                self.form.layout(self.size);
                if self.form.docked_beside_neighbor(&name) == Some(true) {
                    Some((0, 0))
                } else {
                    self.form.docked_extent(&name)
                }
            })
            .flatten();
        // D0a: ACS4 und .jamps – der leere Dock-Bereich wird verborgen (kein Platz, keine Mindestgröße)
        let undocked = if self.fold_docks {
            self.form.undock_hiding_site(&name)
        } else {
            self.form.undock(&name)
        };
        if !undocked {
            return Reaction::default();
        }
        let main_pos = self.main_pos;
        let Some(f) = self.form.undocked_form(&name) else {
            return Reaction::default();
        };
        let size = rect.map_or_else(
            || f.initial_size(),
            |r| (r.w.max(1) as u32, r.h.max(1) as u32),
        );
        let size = clamp_to(f, size);
        let pos = match (main_pos, rect) {
            (Some(p), Some(r)) => Some((p.0 + r.x, p.1 + r.y)),
            _ => None,
        };
        if let Some(p) = self.pl.as_mut() {
            p.open = true;
            p.hidden = false;
            p.size = size;
            p.pos = pos;
            p.generation += 1;
            p.detach_extent = fold;
        }
        let main = match fold {
            Some(e) => {
                if e != (0, 0) {
                    self.folds.insert(name.to_ascii_lowercase(), e);
                }
                let s = clamp_to(
                    &self.form,
                    (
                        self.size.0.saturating_sub(e.0),
                        self.size.1.saturating_sub(e.1),
                    ),
                );
                self.size = s;
                s
            }
            None => self.form.initial_size(),
        };
        Reaction {
            redraw: true,
            resize: Some(main),
            drag_extra: drag.then_some(PL_KEY),
            ..Reaction::default()
        }
    }

    /// Abgelöstes Formular wieder einbetten; das Hauptfenster nimmt die Größe mit ihm an.
    pub fn dock_playlist(&mut self) -> Reaction {
        let Some(name) = self.pl.as_ref().filter(|p| p.open).map(|p| p.name.clone()) else {
            return Reaction::default();
        };
        if !self.form.dock(&name) {
            return Reaction::default();
        }
        let mut stored = None;
        if let Some(p) = self.pl.as_mut() {
            p.open = false;
            p.hidden = false;
            p.generation += 1;
            stored = p.detach_extent.take();
        }
        // S2/D0a (BUG-061): ACS4 und .jamps – das Hauptfenster wächst um den beim Abdocken abgegebenen
        // Platz; D0d: mit Nachbarbereich bleibt die Größe (der Nachbar gibt den Platz zurück)
        let resize = if self.fold_docks {
            self.form.set_docked_shown(&name, true);
            let e = stored
                .or_else(|| {
                    self.form.layout(self.size);
                    (self.form.docked_beside_neighbor(&name) == Some(true)).then_some((0, 0))
                })
                .or_else(|| self.folds.get(&name.to_ascii_lowercase()).copied())
                .or_else(|| self.form.docked_initial_extent(&name))
                .unwrap_or_default();
            let s = clamp_to(&self.form, (self.size.0 + e.0, self.size.1 + e.1));
            self.size = s;
            s
        } else {
            self.form.initial_size()
        };
        Reaction {
            redraw: true,
            resize: Some(resize),
            ..Reaction::default()
        }
    }

    /// D0a (BUG-061, Befund des Spec-Teams): Abdocken durch Ziehen. Ein Druck auf den Kopf der
    /// eingebetteten Playlist (Reiter `PlaylistTabs`/`TabControl`) oder eine freie Fläche ihres
    /// Dock-Bereichs wird gemerkt; verlässt die Maus danach mit gedrückter Taste das
    /// Hauptfenster, dockt die Playlist ab (wo Fensterlagen steuerbar sind, folgt ihr Fenster
    /// der Maus). `Some` = Ereignis verbraucht.
    pub(super) fn detach_gesture(&mut self, event: PointerEvent) -> Option<Reaction> {
        use jam_render::window::PointerButton;
        match event {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                let grip = self.in_detachable(x, y)
                    && self.form.class_at(x, y).is_none_or(|c| {
                        c.eq_ignore_ascii_case("PlaylistTabs")
                            || c.eq_ignore_ascii_case("TabControl")
                    });
                self.detach_press = grip.then_some((x, y));
            }
            PointerEvent::Moved(x, y) if self.detach_press.is_some() => {
                let (w, h) = (self.size.0 as i32, self.size.1 as i32);
                if x < 0 || y < 0 || x >= w || y >= h {
                    self.detach_press = None;
                    self.form.pointer_cancel();
                    return Some(self.detach_playlist(self.positions));
                }
            }
            PointerEvent::Released(..) | PointerEvent::Cancel => self.detach_press = None,
            _ => {}
        }
        None
    }

    /// Lag der Druck (`x`, `y`) im Dock-Bereich des ablösbaren Formulars?
    pub(super) fn in_detachable(&self, x: i32, y: i32) -> bool {
        self.pl
            .as_ref()
            .filter(|p| !p.open)
            .and_then(|p| self.form.docked_form_rect(&p.name))
            .is_some_and(|r| r.contains(x, y))
    }

    /// Fensterliste: das abgelöste Formular.
    pub(super) fn pl_specs(&self) -> Vec<ExtraSpec> {
        let Some(p) = self.pl.as_ref().filter(|p| p.open && !p.hidden) else {
            return Vec::new();
        };
        let Some(f) = self.form.undocked_form(&p.name) else {
            return Vec::new();
        };
        vec![ExtraSpec {
            key: PL_KEY,
            title: format!("{} – {}", crate::i18n::tr("title.playlist"), self.title),
            size: p.size,
            pos: p.pos,
            generation: p.generation,
            min_size: f.min_size(),
            max_size: f.max_size(),
            ..ExtraSpec::default()
        }]
    }

    /// Bild des abgelösten Formulars.
    pub(super) fn pl_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        let name = self.pl.as_ref().filter(|p| p.open)?.name.clone();
        let f = self.form.undocked_form_mut(&name)?;
        let size = clamp_to(f, size);
        f.layout(size);
        let mut s = Surface::for_ui(size.0, size.1)?;
        f.render(&mut s);
        let insets = dock::visible_insets(&s);
        if let Some(p) = self.pl.as_mut() {
            p.size = size;
            p.insets = insets;
        }
        Some(s)
    }

    /// Mausereignis im abgelösten Fenster.
    pub(super) fn pl_pointer(&mut self, event: PointerEvent) -> Reaction {
        if self.menu.is_some() {
            match event {
                PointerEvent::Pressed(..) | PointerEvent::DoubleClicked(..) => {
                    self.menu = None;
                    return Reaction::default();
                }
                PointerEvent::Left | PointerEvent::Released(..) => {}
                _ => return Reaction::default(),
            }
        }
        let Some(name) = self.pl.as_ref().filter(|p| p.open).map(|p| p.name.clone()) else {
            return Reaction::default();
        };
        let Some(f) = self.form.undocked_form_mut(&name) else {
            return Reaction::default();
        };
        let resp = form_pointer(f, event);
        let errors = f.take_script_errors();
        // Schnellsuche und Visualisierung (V4) ins Hauptformular
        let search = self.sync_search();
        self.visual_mode_changed(resp.visual_mode);
        if resp.redraw || search {
            if let Some(p) = self.pl.as_mut() {
                p.generation += 1;
            }
        }
        let mut r = Reaction {
            start_drag: resp.window_drag_started,
            move_by: resp.move_window,
            ..Reaction::default()
        };
        if resp.acted {
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        if let Some(req) = resp.menu {
            self.menu_request = Some((req, Some(PL_KEY)));
            r.start_drag = false;
        }
        for e in errors {
            eprintln!("Skriptfehler: {e}");
        }
        r
    }

    /// Griffzone im Haupt- bzw. weiteren Fenster.
    pub(super) fn edge_hit_at(&self, key: Option<u64>, x: i32, y: i32) -> Option<EdgeHit> {
        if self.menu.is_some() {
            return None;
        }
        let (size, insets, min, max) = match key {
            None => (
                self.size,
                self.insets,
                self.form.min_size(),
                self.form.max_size(),
            ),
            Some(PL_KEY) => {
                let p = self.pl.as_ref().filter(|p| p.open)?;
                let f = self.form.undocked_form(&p.name)?;
                (p.size, p.insets, f.min_size(), f.max_size())
            }
            // F6b (BUG-038): Bibliotheksfenster frei in der Größe änderbar (Grenzen aus dem
            // Formular); vorher fiel es in den Zweig des Equalizers (feste Größe)
            Some(super::mlwin::ML_KEY) => {
                let p = self.forms.library.as_ref().filter(|p| p.open)?;
                let size = self.forms.ml.size.unwrap_or_else(|| p.size());
                (
                    size,
                    Insets::default(),
                    p.form.min_size(),
                    p.form.max_size(),
                )
            }
            Some(k) if k != super::eqwin::EQ_KEY => return None,
            Some(_) => {
                let e = self.eq.as_ref().filter(|e| e.open)?;
                let s = e.form.initial_size();
                (s, e.insets, s, (Some(s.0), Some(s.1)))
            }
        };
        dock::edge_hit(size, insets, x, y, allowed(min, max))
    }

    /// Durchsichtiger Rand des Haupt- bzw. weiteren Fensters.
    pub(super) fn insets_of(&self, key: Option<u64>) -> Insets {
        match key {
            None => self.insets,
            Some(PL_KEY) => self.pl.as_ref().map(|p| p.insets).unwrap_or_default(),
            Some(super::eqwin::EQ_KEY) => self.eq.as_ref().map(|e| e.insets).unwrap_or_default(),
            Some(_) => Insets::default(),
        }
    }

    /// Lage des abgelösten Fensters merken.
    pub(super) fn pl_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.pl.as_mut() {
            p.pos = Some(pos);
        }
    }

    /// Fensterlagen steuerbar (aus der Umgebung der Fensterschicht)?
    pub(super) fn note_env(&mut self, env: &PopupEnv) {
        self.positions = env.positions;
    }

    /// Zustand zum Speichern.
    pub fn window_layout(&self) -> WindowLayout {
        let geom = |pos: Option<(i32, i32)>, size: (u32, u32)| {
            let (x, y) = pos.unwrap_or((0, 0));
            WindowGeom {
                x,
                y,
                w: size.0,
                h: size.1,
            }
        };
        let pl = self.pl.as_ref();
        let mut l = WindowLayout {
            main: Some(geom(self.main_pos, self.size)),
            playlist_detached: self.playlist_detached(),
            playlist: pl.filter(|p| p.open).map(|p| geom(p.pos, p.size)),
            equalizer: self
                .eq
                .as_ref()
                .filter(|e| e.pos.is_some())
                .map(|e| geom(e.pos, e.form.initial_size())),
            visualization: (self.form.visual_mode() != VisualMode::Off)
                .then(|| self.form.visual_mode().name().to_owned()),
            skin_frames: self.skin_frames.clone(),
            ..WindowLayout::default()
        };
        if let Some((k, e)) = self.frame_state_now() {
            l.skin_frames.insert(k, e);
        }
        self.forms.save(&mut l);
        // D2 (`ui-scaling.md` §4): Lagen logisch, dazu Faktor und Gerätelage
        let pct = jam_render::ui_scale_pct();
        if pct != 100 {
            l.scale = pct;
            l.main_screen = self.main_pos.map(|(x, y)| {
                (
                    jam_render::scale_edge(x, pct),
                    jam_render::scale_edge(y, pct),
                )
            });
        }
        l
    }

    /// D2: Lage des Hauptfensters beim Start, wenn der Faktor seit dem Speichern wechselte:
    /// aus der Gerätelage (die Ecke bleibt auf dem Bildschirm, wo sie war).
    pub(super) fn restored_main_pos(&self) -> Option<(i32, i32)> {
        let (saved, screen, _) = self.scale_restore?;
        let pct = jam_render::ui_scale_pct();
        (saved != pct).then(|| {
            (
                jam_render::to_logical(screen.0, pct),
                jam_render::to_logical(screen.1, pct),
            )
        })
    }

    /// D2: nach dem Öffnen einmal: übrige gespeicherte Lagen um denselben logischen Betrag
    /// verschieben wie das Hauptfenster, so bleiben Abstände und Andocken erhalten.
    pub(super) fn apply_scale_restore(&mut self) {
        let Some(new) = self.restored_main_pos() else {
            self.scale_restore = None;
            return;
        };
        let Some((_, _, old)) = self.scale_restore.take() else {
            return;
        };
        let (dx, dy) = (new.0 - old.0, new.1 - old.1);
        let shift = |p: &mut Option<(i32, i32)>| {
            if let Some((x, y)) = p {
                *p = Some((*x + dx, *y + dy));
            }
        };
        if let Some(p) = self.pl.as_mut() {
            shift(&mut p.pos);
        }
        if let Some(e) = self.eq.as_mut() {
            shift(&mut e.pos);
        }
        if let Some(p) = self.forms.infobox.as_mut() {
            shift(&mut p.pos);
        }
        if let Some(p) = self.forms.library.as_mut() {
            shift(&mut p.pos);
        }
    }

    /// Gespeicherten Zustand übernehmen (vor dem Öffnen der Fenster).
    pub fn restore_layout(&mut self, l: &WindowLayout) {
        if l.playlist_detached {
            self.detach_playlist(false);
            if let (Some(g), Some(p)) = (l.playlist, self.pl.as_mut()) {
                p.pos = Some((g.x, g.y));
                p.size = (g.w.max(1), g.h.max(1));
            }
        }
        if let Some(g) = l.main {
            self.main_pos = Some((g.x, g.y));
            self.saved_size = Some(clamp_to(&self.form, (g.w, g.h)));
            // D2: Faktor beim Speichern und Gerätelage (bei 100 % gleich der Lage)
            let saved = l.scale.max(100);
            let screen = l.main_screen.unwrap_or((
                jam_render::scale_edge(g.x, saved),
                jam_render::scale_edge(g.y, saved),
            ));
            self.scale_restore = Some((saved, screen, (g.x, g.y)));
        }
        if let (Some(g), Some(e)) = (l.equalizer, self.eq.as_mut()) {
            e.pos = Some((g.x, g.y));
        }
        self.forms.restore(l);
        if let Some(v) = &l.visualization {
            self.form.set_visual_mode(VisualMode::from_name(v));
        }
        // R2c (BUG-058): ACS4-Skin bzw. .jamps (jamps-format.md §6) – Zustand je Skin, sonst kompakt
        self.skin_frames = l.skin_frames.clone();
        if let Some(s) = self.apply_frame_state() {
            self.saved_size = Some(s);
        }
        self.update();
    }
}

#[cfg(test)]
mod tests {
    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::testskin;
    use jam_render::window::{PointerButton, WindowContent};

    const ENV: PopupEnv = PopupEnv {
        origin: (100, 100),
        screen: (0, 0, 1000, 800),
        positions: true,
        pointer: None,
    };

    fn window() -> FormWindow {
        let (skin, _) = load_skin(&testskin::acs5_window()).unwrap();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.moved((100, 100));
        w.extra_windows(&ENV);
        w.frame(w.initial_size());
        w
    }

    /// Griffzonen am Hauptfenster: Breite fest (`AllowResizeByWidth = False`), Höhe frei.
    #[test]
    fn main_grip_zones() {
        let w = window();
        let (_, h) = testskin::WINDOW_SIZE;
        let h = h as i32;
        assert_eq!(w.initial_size(), testskin::WINDOW_SIZE);
        assert_eq!(
            w.edge_hit(None, 60, h - 3),
            Some(EdgeHit::Resize(dock::Edge::South))
        );
        assert_eq!(
            w.edge_hit(None, 118, 30),
            Some(EdgeHit::Move),
            "rechts: verschieben"
        );
        assert_eq!(
            w.edge_hit(None, 60, 1),
            Some(EdgeHit::Move),
            "oben: verschieben"
        );
        assert_eq!(w.edge_hit(None, 60, 40), None);
    }

    /// Ablösen per Ziehen an der freien Fläche der eingebetteten Playlist; Andocken über das
    /// Menü; Speichern und Wiederherstellen.
    #[test]
    fn detach_dock_and_restore() {
        let mut w = window();
        let (_, h) = testskin::WINDOW_SIZE;
        assert!(w.has_detachable());
        let m = w.main_menu();
        assert!(m.iter().any(|i| i.id == "pl.detach"));
        // Druck auf die Playlist (y > 50), freie Fläche
        let y = testskin::WINDOW_TOP + 20;
        w.pointer(PointerEvent::Moved(30, y));
        let r = w.pointer(PointerEvent::Pressed(30, y, PointerButton::Left));
        assert_eq!(r.drag_extra, Some(PL_KEY), "{r:?}");
        assert!(!r.start_drag);
        assert_eq!(
            r.resize,
            Some((testskin::WINDOW_SIZE.0, testskin::WINDOW_TOP as u32))
        );
        assert!(w.playlist_detached());
        let specs = w.extra_windows(&ENV);
        let pl = specs.iter().find(|s| s.key == PL_KEY).unwrap();
        assert_eq!(pl.pos, Some((100, 100 + testskin::WINDOW_TOP)));
        assert_eq!(
            pl.size,
            (testskin::WINDOW_SIZE.0, h - testskin::WINDOW_TOP as u32)
        );
        w.pointer(PointerEvent::Released(30, y, PointerButton::Left));
        // Bild des abgelösten Fensters: Playlistfläche blau
        let s = w.render_extra(PL_KEY, pl.size).unwrap();
        assert_eq!(s.pixel(5, 5), Some(testskin::px(0, 0, 255)));
        // Hauptfenster ohne Playlist
        w.frame((testskin::WINDOW_SIZE.0, testskin::WINDOW_TOP as u32));
        w.extra_moved(PL_KEY, (100, 160));
        let saved = w.window_layout();
        assert!(saved.playlist_detached);
        assert_eq!(
            saved.playlist,
            Some(WindowGeom {
                x: 100,
                y: 160,
                w: pl.size.0,
                h: pl.size.1
            })
        );
        assert_eq!(saved.main.map(|g| (g.x, g.y, g.h)), Some((100, 100, 50)));
        // Menü: andocken
        let m = w.main_menu();
        assert!(m.iter().any(|i| i.id == "pl.dock"));
        let r = w.run_menu_command("pl.dock");
        assert_eq!(r.resize, Some(testskin::WINDOW_SIZE));
        assert!(!w.playlist_detached());
        assert!(w.extra_windows(&ENV).iter().all(|s| s.key != PL_KEY));
        // Neustart: Zustand wiederherstellen
        let (skin, _) = load_skin(&testskin::acs5_window()).unwrap();
        let mut w2 = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w2.restore_layout(&saved);
        assert!(w2.playlist_detached());
        assert_eq!(w2.initial_position(), Some((100, 100)));
        assert_eq!(w2.initial_size(), (testskin::WINDOW_SIZE.0, 50));
        let specs = w2.extra_windows(&ENV);
        let pl2 = specs.iter().find(|s| s.key == PL_KEY).unwrap();
        assert_eq!(pl2.pos, Some((100, 160)));
        assert_eq!(pl2.size, pl.size);
        // Tasten gehen an die abgelöste Playlist
        assert!(w2.list_form().key_playlist_ui().is_some() || w2.list_form().name() != MAIN_FORM);
    }

    /// Ohne steuerbare Fensterlagen (Wayland) löst Ziehen nicht ab.
    #[test]
    fn no_detach_without_positions() {
        let mut w = window();
        w.extra_windows(&PopupEnv {
            positions: false,
            ..ENV
        });
        let y = testskin::WINDOW_TOP + 20;
        let r = w.pointer(PointerEvent::Pressed(30, y, PointerButton::Left));
        assert!(r.drag_extra.is_none());
        assert!(r.start_drag);
        assert!(!w.playlist_detached());
        // Menü geht trotzdem
        let r = w.run_menu_command("pl.detach");
        assert!(r.resize.is_some());
        assert!(w.playlist_detached());
    }
}
