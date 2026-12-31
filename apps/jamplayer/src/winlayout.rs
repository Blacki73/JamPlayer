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
//! - **Wieder andocken durch Ziehen** (BUG-083, Prüfliste 0.13.0, Rückfrage 530): Wird das
//!   abgelöste Fenster an die Seite des Hauptfensters gezogen, an der es angedockt war (unten,
//!   rechts bzw. links), und rastet es dort bündig ein (sichtbare Ränder höchstens
//!   [`dock::SNAP`] auseinander, quer dazu mindestens zur Hälfte überdeckt), dockt es wieder
//!   an – sofern es beim letzten Druck in das Fenster bzw. am Ende des Ablöse-Ziehens nicht
//!   dort lag (sonst dockte es beim Ablösen bzw. durch Lagen beim Öffnen sofort wieder an).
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
    /// N10 (Antwort 536): ACS5 – Änderung der Größe des Hauptfensters beim Abdocken (vorher
    /// minus nachher, Breite, Höhe); Andocken nimmt sie zurück. `None` nach einem Neustart.
    pub detach_delta: Option<(i64, i64)>,
    /// BUG-083: Seite des Hauptfensters, an der das Formular angedockt war
    pub side: DockSide,
    /// BUG-083: Beim letzten Druck in das Fenster (bzw. am Ende des Ablöse-Ziehens) lag es
    /// nicht an der Andockstelle; Zurückziehen dorthin dockt an
    pub redock_armed: bool,
}

/// BUG-083: Seite des Hauptfensters, an der das ablösbare Formular angedockt ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockSide {
    #[default]
    Bottom,
    Right,
    Left,
}

/// BUG-083: Seite des Dock-Bereichs `r` im Hauptfenster der Größe `size`: unten, wenn er
/// unten anliegt und mindestens die halbe Breite hat, sonst rechts bzw. links anliegend,
/// sonst unten.
pub fn dock_side(r: jam_render::Rect, size: (u32, u32)) -> DockSide {
    let (w, h) = (size.0 as i32, size.1 as i32);
    if r.bottom() >= h - 2 && r.w * 2 >= w {
        DockSide::Bottom
    } else if r.right() >= w - 2 {
        DockSide::Right
    } else if r.x <= 2 {
        DockSide::Left
    } else {
        DockSide::Bottom
    }
}

/// BUG-083: Liegt das sichtbare Rechteck `pl` des abgelösten Fensters bündig an der Seite
/// `side` des sichtbaren Hauptfensters `main` (Abstand höchstens [`dock::SNAP`], quer dazu zur
/// Hälfte überdeckt)?
pub fn at_dock_side(side: DockSide, main: jam_render::Rect, pl: jam_render::Rect) -> bool {
    let overlap = |a0: i32, a1: i32, b0: i32, b1: i32| (a1.min(b1) - a0.max(b0)).max(0);
    match side {
        DockSide::Bottom => {
            (pl.y - main.bottom()).abs() <= dock::SNAP
                && overlap(pl.x, pl.right(), main.x, main.right()) * 2 >= pl.w.min(main.w).max(1)
        }
        DockSide::Right | DockSide::Left => {
            let gap = if side == DockSide::Right {
                pl.x - main.right()
            } else {
                main.x - pl.right()
            };
            gap.abs() <= dock::SNAP
                && overlap(pl.y, pl.bottom(), main.y, main.bottom()) * 2 >= pl.h.min(main.h).max(1)
        }
    }
}

/// Ablösbares Formular: die eingebettete Playlist des Hauptformulars, nie die Bibliothek
/// (BUG-086: M5 bettet `ml` vor `playlistframe` ein).
pub fn pane_of(form: &Form) -> Option<PlPane> {
    let name = form.detachable_playlist_form()?.to_string();
    Some(PlPane {
        name,
        open: false,
        pos: None,
        size: (1, 1),
        generation: 0,
        insets: Insets::default(),
        hidden: false,
        detach_extent: None,
        detach_delta: None,
        side: DockSide::Bottom,
        redock_armed: false,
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
        // BUG-137 (`skin-kompatibilitaet.md` §3): Dock-Bereich mit `Restriction` =
        // `NoUndocking` – kein Abdocken per Ziehen (per Skript bzw. Menü weiter möglich)
        if drag && self.form.undock_restricted(&name) {
            return Reaction::default();
        }
        // BUG-083: vor dem ersten Bild (Wiederherstellen beim Start) ist noch nichts angeordnet
        if self
            .form
            .docked_form_rect(&name)
            .is_none_or(|r| r.is_empty())
        {
            self.form.layout(self.size);
        }
        let rect = self.form.docked_form_rect(&name);
        let side = rect
            .filter(|r| !r.is_empty())
            .map_or(DockSide::Bottom, |r| dock_side(r, self.size));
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
        // BUG-095 (echtes M5, natives ACS5, Antwort 539): Liegt ein Nachbar daneben, übernimmt
        // er den Platz (`skin-layout.md` §7.14 v0.6) und das Hauptfenster behält seine Größe
        let keep_size = !self.fold_docks && {
            self.form.layout(self.size);
            self.form.docked_beside_neighbor(&name) == Some(true)
        };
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
        // Antwort 183: an derselben Stelle. BUG-095 (N3): Übernimmt ein Nachbar den Platz und
        // behält das Hauptfenster seine Größe, läge das Fenster dort über dem Hauptfenster und
        // verdeckte den Nachbarn (M5: schwarze Fläche ohne Compositor) – über das Menü
        // abgedockt öffnet es deshalb außen an der Andockseite, mit Abstand (kein sofortiges
        // Einrasten). Beim Ablöse-Ziehen folgt es der Maus wie bisher (Rückfrage 540).
        let beside = !drag && (keep_size || fold == Some((0, 0)));
        let gap = 2 * jam_render::dock::SNAP;
        let ins = self.insets;
        let (mw, mh) = (self.size.0 as i32, self.size.1 as i32);
        let pos = match (main_pos, rect) {
            (Some(p), Some(r)) if beside => Some(match side {
                DockSide::Right => (p.0 + mw - ins.right + gap, p.1 + r.y),
                DockSide::Left => (p.0 + ins.left - size.0 as i32 - gap, p.1 + r.y),
                DockSide::Bottom => (p.0 + r.x, p.1 + mh - ins.bottom + gap),
            }),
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
            p.side = side;
            p.redock_armed = false;
        }
        let before = self.size;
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
            None if keep_size => self.size,
            None => {
                // BUG-083: Größe gleich übernehmen (Andockstelle beim Ende des Ziehens)
                self.size = self.form.initial_size();
                self.size
            }
        };
        // BUG-099: Abdocken gibt Platz ab, vergrößert das Hauptfenster aber nie (die
        // Startgröße bzw. die Mindestgröße ohne den Bereich kann größer sein als das Fenster)
        let main = if main.0 > before.0 || main.1 > before.1 {
            let s = clamp_to(&self.form, (main.0.min(before.0), main.1.min(before.1)));
            self.size = s;
            s
        } else {
            main
        };
        if let Some(p) = self.pl.as_mut() {
            p.detach_delta = fold.is_none().then(|| {
                (
                    i64::from(before.0) - i64::from(main.0),
                    i64::from(before.1) - i64::from(main.1),
                )
            });
        }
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
        let mut delta = None;
        if let Some(p) = self.pl.as_mut() {
            p.open = false;
            p.hidden = false;
            p.generation += 1;
            stored = p.detach_extent.take();
            delta = p.detach_delta.take();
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
        } else if let Some((dw, dh)) = delta {
            // N10 (Antwort 536): Abdocken rückwärts – die Größe von vor dem Abdocken (bzw. die
            // seitdem veränderte Größe plus den beim Abdocken abgegebenen Platz)
            let grow = |v: u32, d: i64| (i64::from(v) + d).clamp(1, i64::from(u32::MAX)) as u32;
            let s = clamp_to(&self.form, (grow(self.size.0, dw), grow(self.size.1, dh)));
            self.size = s;
            s
        } else {
            self.size = self.form.initial_size();
            self.size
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
            PointerEvent::Released(..) | PointerEvent::Cancel => {
                self.detach_press = None;
                // BUG-083: Ende des Ablöse-Ziehens
                self.arm_redock();
            }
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
        if matches!(event, PointerEvent::Pressed(..)) {
            self.arm_redock();
        } else {
            // BUG-089: Ein Druck in die Griffzone am Rand verschiebt in der Fensterschicht und
            // kommt hier nie an – schon die Maus im Fenster (abseits der Andockstelle) gilt
            self.arm_redock_away();
        }
        // BUG-083: Ziehen endet an der Andockseite – gleich andocken
        if matches!(event, PointerEvent::Released(..)) {
            if let Some(r) = self.take_redock() {
                return r;
            }
        }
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
        if let Some(k) = key.filter(|&k| super::undockwin::is_undock_key(k)) {
            return self.undock_edge_hit(k, x, y);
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
            Some(k) if super::undockwin::is_undock_key(k) => self.undock_insets(k),
            Some(_) => Insets::default(),
        }
    }

    /// Lage des abgelösten Fensters merken; BUG-083: bündig an der Andockseite → wieder
    /// andocken (im nächsten Takt, [`FormWindow::take_redock`]).
    pub(super) fn pl_moved(&mut self, pos: (i32, i32)) {
        let main = self.main_pos.map(|m| self.insets.visible(m, self.size));
        let Some(p) = self.pl.as_mut() else {
            return;
        };
        p.pos = Some(pos);
        let (Some(main), true, false) = (main, p.open, p.hidden) else {
            return;
        };
        if p.redock_armed && at_dock_side(p.side, main, p.insets.visible(pos, p.size)) {
            self.redock_pending = true;
        }
    }

    /// BUG-083: Nutzeraktion am abgelösten Fenster (Druck darin, Ende des Ablöse-Ziehens):
    /// liegt es dann nicht an der Andockstelle, darf Zurückziehen wieder andocken. Lagen, die
    /// die Fensterschicht beim Öffnen meldet, zählen so nicht.
    pub(super) fn arm_redock(&mut self) {
        let main = self.main_pos.map(|m| self.insets.visible(m, self.size));
        let Some(p) = self.pl.as_mut().filter(|p| p.open) else {
            return;
        };
        if let (Some(main), Some(pos)) = (main, p.pos) {
            p.redock_armed = !at_dock_side(p.side, main, p.insets.visible(pos, p.size));
        }
    }

    /// BUG-089: wie [`FormWindow::arm_redock`], hebt eine Bereitschaft aber nie auf (Maus im
    /// abgelösten Fenster, während es schon zur Andockstelle gezogen wird).
    pub(super) fn arm_redock_away(&mut self) {
        let main = self.main_pos.map(|m| self.insets.visible(m, self.size));
        let Some(p) = self.pl.as_mut().filter(|p| p.open && !p.redock_armed) else {
            return;
        };
        if let (Some(main), Some(pos)) = (main, p.pos) {
            p.redock_armed = !at_dock_side(p.side, main, p.insets.visible(pos, p.size));
        }
    }

    /// BUG-083: anstehendes Wiederandocken ausführen.
    pub(super) fn take_redock(&mut self) -> Option<Reaction> {
        if !std::mem::take(&mut self.redock_pending) || !self.playlist_detached() {
            return None;
        }
        Some(self.dock_playlist())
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
        l.skin_counters = self.skin_counters_now();
        l.skin_windows = self.skin_windows_now();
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
                p.redock_armed = false;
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
        // BUG-112: gemerkte Zähler des Skins (Farbschema)
        self.skin_counters = l.skin_counters.clone();
        self.restore_skin_counters();
        self.skin_windows = l.skin_windows.clone();
        self.restore_skin_windows();
        if let Some(s) = self.apply_frame_state() {
            self.saved_size = Some(s);
        }
        // BUG-125 (Antwort 560): erster Start – die Bibliothek ohne Dock-Bereich als eigenes
        // Fenster nach `InitialVisible` ihres Formulars (fehlt = sichtbar)
        if l.is_empty() && !self.ml_embedded() && self.has_library_window() {
            let hidden = self
                .forms
                .library
                .as_ref()
                .and_then(|p| p.form.form_property("InitialVisible"))
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"));
            self.set_library_open(!hidden);
        }
        // BUG-143 (`skin-kompatibilitaet.md` §5, Antwort 560): erster Start – das
        // Equalizer-Fenster des Skins nach `InitialVisible` seines Formulars (fehlt = sichtbar)
        if l.is_empty() {
            let shown = self.eq.as_ref().map(|e| {
                !e.form
                    .form_property("InitialVisible")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
            });
            if shown == Some(true) {
                self.set_equalizer_open(true);
            }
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
        // BUG-083: Andockseite auch beim Wiederherstellen vor dem ersten Bild
        assert_eq!(w2.pl.as_ref().unwrap().side, DockSide::Bottom);
        assert_eq!(w2.initial_position(), Some((100, 100)));
        assert_eq!(w2.initial_size(), (testskin::WINDOW_SIZE.0, 50));
        let specs = w2.extra_windows(&ENV);
        let pl2 = specs.iter().find(|s| s.key == PL_KEY).unwrap();
        assert_eq!(pl2.pos, Some((100, 160)));
        assert_eq!(pl2.size, pl.size);
        // Tasten gehen an die abgelöste Playlist
        assert!(w2.list_form().key_playlist_ui().is_some() || w2.list_form().name() != MAIN_FORM);
    }

    /// BUG-086 (M5): Hauptformular mit der Bibliothek `ml` vor der Playlist –
    /// „Playlist abdocken“ löst die Playlist, die Bibliothek bleibt eingebettet; nach dem
    /// Andocken lässt sich die Playlist erneut abdocken.
    #[test]
    fn detach_playlist_not_library() {
        let (skin, _) = load_skin(&testskin::acs5_ml_before_playlist()).unwrap();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.moved((100, 100));
        w.extra_windows(&ENV);
        w.frame(w.initial_size());
        assert_eq!(w.form.docked_form_names(), ["ml", "PlaylistFrame"]);
        assert_eq!(
            w.pl.as_ref().map(|p| p.name.as_str()),
            Some("PlaylistFrame")
        );
        for round in 0..2 {
            let r = w.run_menu_command("pl.detach");
            assert!(r.resize.is_some(), "Runde {round}: {r:?}");
            assert!(w.playlist_detached());
            assert_eq!(
                w.form.undocked_form_names(),
                ["PlaylistFrame"],
                "Runde {round}"
            );
            assert!(
                w.form.docked_form_named("ml").is_some(),
                "Bibliothek bleibt eingebettet"
            );
            assert!(w.ml_embedded(), "Runde {round}");
            w.frame(w.initial_size());
            w.run_menu_command("pl.dock");
            assert!(!w.playlist_detached());
            assert_eq!(w.form.docked_form_names(), ["ml", "PlaylistFrame"]);
            w.frame(w.initial_size());
        }
    }

    /// N10 (Antwort 536, BUG-089, M5): Playlist (`playlistframe`) links neben der Bibliothek
    /// `ml` in einem SplitView, Teiler verschoben. Abdocken: das Hauptfenster behält seine
    /// Größe, `ml` übernimmt den Platz. Wiederandocken – über das Menü, durch Ziehen an die
    /// Andockseite und nach einem Neustart mit abgelöster Playlist – ist Abdocken rückwärts:
    /// `ml` gibt den Platz zurück, die Playlist liegt an der alten Stelle in der alten Größe.
    #[test]
    fn redock_restores_split_beside_library() {
        let load = || {
            let (mut skin, _) = load_skin(&testskin::acs5_ml_beside_playlist()).unwrap();
            // M5: Skin mit `CompatibilityMode` 4 (leerer Bereich verborgen, Nachbar füllt)
            skin.compatibility_mode = Some(4);
            let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            w.moved((100, 100));
            w
        };
        let rects = |w: &FormWindow| {
            (
                w.form.docked_form_rect("playlistframe"),
                w.form.docked_form_rect("ml"),
            )
        };
        let mut w = load();
        let size = (420, 250);
        w.extra_windows(&ENV);
        w.frame(size);
        assert_eq!(
            w.pl.as_ref().map(|p| p.name.as_str()),
            Some("PlaylistFrame")
        );
        let sp = w.form.first_splitter().expect("Teiler");
        w.form.set_split_size(sp, 70);
        w.frame(size);
        let before = rects(&w);
        let (pl, ml) = (before.0.unwrap(), before.1.unwrap());
        assert_eq!((pl.x, pl.w), (0, 70), "{before:?}");
        assert!(ml.x > pl.right(), "Bibliothek rechts daneben: {before:?}");
        let ml_full = |w: &FormWindow| {
            let (p, m) = rects(w);
            assert!(p.is_none());
            let m = m.unwrap();
            assert_eq!((m.x, m.w), (0, size.0 as i32), "Bibliothek füllt");
        };
        // 1. Menü
        let r = w.run_menu_command("pl.detach");
        assert_eq!(r.resize, Some(size), "Größe bleibt");
        w.frame(size);
        ml_full(&w);
        let r = w.run_menu_command("pl.dock");
        assert_eq!(r.resize, Some(size));
        w.frame(size);
        assert_eq!(rects(&w), before, "Menü: Aufteilung wie vor dem Abdocken");
        // 2. abdocken, dann durch Ziehen zurück an die linke Kante des Hauptfensters
        let r = w.run_menu_command("pl.detach");
        assert_eq!(r.resize, Some(size), "{r:?}");
        assert_eq!(w.pl.as_ref().unwrap().side, DockSide::Left);
        w.frame(size);
        ml_full(&w);
        let pl_size = w.pl.as_ref().unwrap().size;
        w.render_extra(PL_KEY, pl_size).unwrap();
        w.extra_moved(PL_KEY, (400, 500));
        let saved = w.window_layout();
        w.extra_pointer(PL_KEY, PointerEvent::Moved(5, 5));
        w.extra_moved(PL_KEY, (100 - pl_size.0 as i32 - 3, 100 + pl.y));
        let r = WindowContent::external(&mut w);
        assert_eq!(r.resize, Some(size), "{r:?}");
        assert!(!w.playlist_detached());
        w.frame(size);
        assert_eq!(rects(&w), before, "Ziehen: Aufteilung wie vor dem Abdocken");
        // 3. Neustart mit abgelöster Playlist, dann andocken. Den Teiler im Hauptfenster
        // verschiebt nur die Engine (nicht gemerkt): alte Aufteilung = die des Skins
        assert!(saved.playlist_detached);
        let mut w = load();
        w.extra_windows(&ENV);
        w.frame(size);
        let before = rects(&w);
        let mut w = load();
        w.restore_layout(&saved);
        assert!(w.playlist_detached());
        assert_eq!(w.initial_size(), size);
        w.extra_windows(&ENV);
        w.frame(size);
        ml_full(&w);
        let r = w.run_menu_command("pl.dock");
        assert_eq!(r.resize, Some(size), "{r:?}");
        w.frame(size);
        assert_eq!(
            rects(&w),
            before,
            "Neustart: Aufteilung wie vor dem Abdocken"
        );
    }

    /// BUG-095 (M5, Antwort 536): In jedem Aufbau, in dem die Playlist neben der Bibliothek
    /// liegt ([`testskin::M5Variant`]: Teiler, Spalte mit fester Größe, Bild und Knopf,
    /// Bibliothek mit fester Breite, kein `laClient`, Sichtbarkeit per Binding, Seite einer
    /// `LayoutTabbedGroup`, Ränder), nimmt `ml` nach „Playlist abdocken“ die ganze Breite ein
    /// (die Spalte ist verborgen), das Hauptfenster behält seine Größe. Andocken stellt die
    /// Aufteilung von vorher her.
    #[test]
    fn m5_library_takes_space_in_all_layouts() {
        for v in testskin::M5Variant::ALL {
            let (mut skin, _) = load_skin(&testskin::acs5_m5_variant(v)).unwrap();
            skin.compatibility_mode = Some(4);
            let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            w.moved((100, 100));
            w.restore_layout(&WindowLayout::default());
            w.extra_windows(&ENV);
            let size = w.initial_size();
            w.frame(size);
            let rects = |w: &FormWindow| {
                (
                    w.form.docked_form_rect("playlistframe"),
                    w.form.docked_form_rect("ml"),
                    w.form.find("PLCol").map(|n| (n.rect, n.visible)),
                )
            };
            let before = rects(&w);
            let (Some(pl), Some(ml)) = (before.0, before.1) else {
                panic!("{v:?}: beide eingebettet: {before:?}");
            };
            let col = before.2.map_or(pl, |c| c.0);
            assert!(!pl.is_empty() && !ml.is_empty(), "{v:?}: {before:?}");
            assert_eq!(
                w.form.docked_beside_neighbor("playlistframe"),
                Some(true),
                "{v:?}: nebeneinander {before:?}"
            );
            let r = w.run_menu_command("pl.detach");
            assert_eq!(r.resize, Some(size), "{v:?}: Größe bleibt");
            assert!(w.playlist_detached(), "{v:?}");
            w.frame(size);
            let after = rects(&w);
            let ml2 = after.1.unwrap_or_else(|| panic!("{v:?}: ml bleibt"));
            let (left, right) = (col.x.min(ml.x), col.right().max(ml.right()));
            assert!(
                ml2.x <= left + 4 && ml2.right() >= right - 4,
                "{v:?}: Bibliothek füllt nicht: Spalte {col:?}, ml {ml:?} → {ml2:?}"
            );
            if let Some((_, vis)) = after.2 {
                assert!(!vis, "{v:?}: Spalte verborgen");
            }
            let r = w.run_menu_command("pl.dock");
            assert_eq!(r.resize, Some(size), "{v:?}");
            w.frame(size);
            assert_eq!(rects(&w), before, "{v:?}: Aufteilung wie vor dem Abdocken");
        }
    }

    /// BUG-095 (echtes M5, Antwort 539, `skin-layout.md` §7.14 v0.6): natives ACS5 (ohne
    /// `CompatibilityMode` 4) mit Playlist und Bibliothek in einem `LayoutSplitView`. Nach
    /// „Playlist abdocken“ bekommt `ml` den ganzen Inhalt des SplitView (vorher blieb der leere
    /// Dock-Bereich in Playlist-Breite stehen: durchsichtiger Streifen), das Hauptfenster
    /// behält seine Größe, Andocken stellt die Aufteilung her.
    #[test]
    fn m5_native_split_library_takes_space() {
        for v in [testskin::M5Variant::Float, testskin::M5Variant::Split] {
            let (skin, _) = load_skin(&testskin::acs5_m5_variant(v)).unwrap();
            assert_eq!(skin.compatibility_mode, None);
            let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            w.moved((100, 100));
            w.restore_layout(&WindowLayout::default());
            w.extra_windows(&ENV);
            let size = w.initial_size();
            w.frame(size);
            let split = w.form.find("Split").map(|n| n.rect).unwrap();
            let pl = w.form.docked_form_rect("playlistframe").unwrap();
            let ml = w.form.docked_form_rect("ml").unwrap();
            let before = (pl, ml);
            assert!(
                !pl.is_empty() && w.form.docked_beside_neighbor("playlistframe") == Some(true),
                "{v:?}: nebeneinander {before:?}"
            );
            let r = w.run_menu_command("pl.detach");
            assert_eq!(r.resize, Some(size), "{v:?}: Größe bleibt");
            w.frame(size);
            let ml2 = w.form.docked_form_rect("ml").unwrap();
            // ContentExtends: das Formular reicht über den Dock-Bereich hinaus
            assert!(
                ml2.x <= split.x && ml2.right() >= split.right(),
                "{v:?}: ml füllt den SplitView {split:?} nicht: {ml:?} → {ml2:?}"
            );
            assert_eq!(
                w.form.find("Split").unwrap().splitter,
                None,
                "{v:?}: keine Teilerspur"
            );
            let r = w.run_menu_command("pl.dock");
            assert_eq!(r.resize, Some(size), "{v:?}");
            w.frame(size);
            assert_eq!(
                (
                    w.form.docked_form_rect("playlistframe").unwrap(),
                    w.form.docked_form_rect("ml").unwrap()
                ),
                before,
                "{v:?}: Aufteilung wie vor dem Abdocken"
            );
        }
    }

    /// BUG-095 (N3, echtes M5): Nach dem Abdocken ist die Fläche, die `ml` jetzt einnimmt, auch
    /// rechts der alten Grenze des Dock-Bereichs gemalt (vorher: Layout richtig, gezeichnet
    /// nur bis zur alten rechten Kante, rechts davon durchsichtig). Ebenso nach dem
    /// Wiederandocken und nach einem Neustart mit abgedockter Playlist.
    #[test]
    fn m5_native_library_painted_beyond_old_edge() {
        let data = testskin::acs5_m5_variant(testskin::M5Variant::Float);
        let (skin, _) = load_skin(&data).unwrap();
        let open = |layout: &WindowLayout| {
            let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            w.moved((100, 100));
            w.restore_layout(layout);
            w.extra_windows(&ENV);
            w
        };
        let alpha = |w: &mut FormWindow, size: (u32, u32), x: i32, y: i32| {
            let s = WindowContent::render(w, size).unwrap();
            s.pixel(x, y).map_or(0, |p| p[3])
        };
        let mut w = open(&WindowLayout::default());
        let size = w.initial_size();
        w.frame(size);
        let ml = w.form.docked_form_rect("ml").unwrap();
        let pl = w.form.docked_form_rect("playlistframe").unwrap();
        let site = w.form.find("MLSite").unwrap().rect;
        let y = site.y + site.h / 2;
        assert_eq!(
            alpha(&mut w, size, site.x + site.w / 2, y),
            255,
            "ml gemalt: {ml:?}"
        );
        // Punkt rechts der alten Grenze, innerhalb des SplitView (vorher Playlist)
        let x = (site.right() + pl.right()) / 2;
        w.run_menu_command("pl.detach");
        assert_eq!(
            alpha(&mut w, size, x, y),
            255,
            "nach Abdocken bei ({x}, {y}) gemalt: Grenze alt {site:?}, ml jetzt {:?}",
            w.form.docked_form_rect("ml")
        );
        // abgelöstes Fenster: Lage und Bild (Diagnose BUG-095 N3)
        let spec = w
            .extra_windows(&ENV)
            .into_iter()
            .find(|s| s.key == PL_KEY)
            .expect("Playlist-Fenster");
        let pls = w.render_extra(PL_KEY, spec.size).unwrap();
        let (pw, ph) = (pls.width() as i32, pls.height() as i32);
        let opaque = (0..ph)
            .flat_map(|yy| (0..pw).map(move |xx| (xx, yy)))
            .filter(|&(xx, yy)| pls.pixel(xx, yy).is_some_and(|p| p[3] > 0))
            .count();
        eprintln!(
            "Playlist-Fenster: Lage {:?}, Größe {:?}, Hauptfenster bei (100, 100) {size:?}, \
             gemalt {opaque} von {}",
            spec.pos,
            spec.size,
            pw * ph
        );
        assert!(
            opaque * 2 > (pw * ph) as usize,
            "Playlist-Fenster kaum gemalt"
        );
        // N3: Das Fenster liegt nicht über dem Hauptfenster (sonst verdeckt es die Fläche, die
        // `ml` übernommen hat; in M5 malt das abgelöste Formular dort kaum etwas: schwarz)
        let (px, py) = spec.pos.expect("Lage");
        let main_r = jam_render::Rect::new(100, 100, size.0 as i32, size.1 as i32);
        let pl_r = jam_render::Rect::new(px, py, spec.size.0 as i32, spec.size.1 as i32);
        assert!(
            main_r.intersect(&pl_r).is_empty(),
            "Playlist-Fenster {pl_r:?} über dem Hauptfenster {main_r:?}"
        );
        // Neustart mit abgedockter Playlist
        let layout = w.window_layout();
        let mut w2 = open(&layout);
        assert!(w2.playlist_detached());
        assert_eq!(alpha(&mut w2, size, x, y), 255, "nach Neustart gemalt");
        // Wiederandocken: Playlist wieder an ihrer Stelle, gemalt
        w.run_menu_command("pl.dock");
        assert_eq!(w.form.docked_form_rect("playlistframe"), Some(pl));
        assert_eq!(alpha(&mut w, size, site.x + site.w / 2, y), 255);
    }

    /// N10 (Antwort 536): ACS5 ohne `CompatibilityMode` 4 – Andocken stellt die vom Nutzer
    /// gewählte Größe von vor dem Abdocken und die Aufteilung wieder her (vorher: Startgröße),
    /// über das Menü und durch Ziehen. BUG-095 (Antwort 539): Die Bibliothek liegt daneben und
    /// übernimmt den Platz, das Fenster behält beim Abdocken seine Größe (vorher: Startgröße).
    /// Hat der Nutzer das Fenster abgedockt vergrößert, bleibt es beim Andocken so groß.
    #[test]
    fn redock_restores_size_acs5() {
        let (skin, _) = load_skin(&testskin::acs5_ml_beside_playlist()).unwrap();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.moved((100, 100));
        w.extra_windows(&ENV);
        let rects = |w: &FormWindow| {
            (
                w.form.docked_form_rect("playlistframe"),
                w.form.docked_form_rect("ml"),
            )
        };
        let size = (500, 300);
        w.frame(size);
        let before = rects(&w);
        assert!(before.0.is_some() && before.1.is_some());
        let r = w.run_menu_command("pl.detach");
        let small = r.resize.expect("Größe beim Abdocken");
        assert_eq!(small, size, "Nachbar übernimmt, Größe bleibt");
        w.frame(small);
        let r = w.run_menu_command("pl.dock");
        assert_eq!(r.resize, Some(size), "Menü: Größe wie vor dem Abdocken");
        w.frame(size);
        assert_eq!(rects(&w), before, "Menü: Aufteilung wie vor dem Abdocken");
        // abdocken, abgedockt 30 px breiter ziehen, durch Ziehen an die linke Kante andocken
        let r = w.run_menu_command("pl.detach");
        let small = r.resize.unwrap();
        assert_eq!(w.pl.as_ref().unwrap().side, DockSide::Left);
        let wider = (small.0 + 30, small.1);
        w.frame(wider);
        let pl_size = w.pl.as_ref().unwrap().size;
        w.render_extra(PL_KEY, pl_size).unwrap();
        w.extra_moved(PL_KEY, (400, 500));
        w.extra_pointer(PL_KEY, PointerEvent::Moved(5, 5));
        let y = before.0.unwrap().y;
        w.extra_moved(PL_KEY, (100 - pl_size.0 as i32 - 3, 100 + y));
        let r = WindowContent::external(&mut w);
        assert_eq!(r.resize, Some((size.0 + 30, size.1)), "{r:?}");
        assert!(!w.playlist_detached());
    }

    /// BUG-083: Zurückziehen an die Unterkante des Hauptfensters dockt wieder an – erst nach
    /// Verlassen der Andockstelle, nur bündig und zur Hälfte überdeckt.
    #[test]
    fn drag_back_redocks() {
        let mut w = window();
        let top = testskin::WINDOW_TOP;
        let y = top + 20;
        w.pointer(PointerEvent::Pressed(30, y, PointerButton::Left));
        assert!(w.playlist_detached());
        assert_eq!(w.pl.as_ref().unwrap().side, DockSide::Bottom);
        w.pointer(PointerEvent::Released(30, y, PointerButton::Left));
        w.frame((testskin::WINDOW_SIZE.0, top as u32));
        let pl_size = w.pl.as_ref().unwrap().size;
        let render = w.render_extra(PL_KEY, pl_size);
        assert!(render.is_some());
        // Lagen beim Öffnen (auch 0,0) und Ziehen ohne vorherigen Druck: kein Andocken
        w.extra_moved(PL_KEY, (0, 0));
        w.extra_moved(PL_KEY, (100, 100 + top));
        w.extra_moved(PL_KEY, (100, 300));
        w.extra_moved(PL_KEY, (100, 100 + top + 3));
        assert!(w.take_redock().is_none());
        // Druck an der Andockstelle: nicht scharf
        w.extra_pointer(PL_KEY, PointerEvent::Pressed(5, 5, PointerButton::Left));
        w.extra_pointer(PL_KEY, PointerEvent::Released(5, 5, PointerButton::Left));
        w.extra_moved(PL_KEY, (100, 100 + top + 2));
        assert!(w.take_redock().is_none());
        // Druck abseits, dann seitlich zu weit versetzt heran: bleibt abgelöst
        w.extra_moved(PL_KEY, (100, 300));
        w.extra_pointer(PL_KEY, PointerEvent::Pressed(5, 5, PointerButton::Left));
        w.extra_moved(PL_KEY, (100 + pl_size.0 as i32, 100 + top + 3));
        assert!(w.take_redock().is_none());
        // 20 px darunter: kein Einrasten
        w.extra_moved(PL_KEY, (100, 100 + top + 20));
        assert!(w.take_redock().is_none());
        // bündig (Abstand 5): dockt an, das Hauptfenster wächst wieder
        w.extra_moved(PL_KEY, (110, 100 + top + 5));
        let r = WindowContent::external(&mut w);
        assert_eq!(r.resize, Some(testskin::WINDOW_SIZE), "{r:?}");
        assert!(!w.playlist_detached());
        assert!(w.extra_windows(&ENV).iter().all(|s| s.key != PL_KEY));
        assert!(w.take_redock().is_none());
    }

    /// BUG-083: Seiten des Dock-Bereichs und bündige Lage.
    #[test]
    fn dock_side_and_flush() {
        use jam_render::Rect;
        assert_eq!(
            dock_side(Rect::new(0, 50, 300, 150), (300, 200)),
            DockSide::Bottom
        );
        assert_eq!(
            dock_side(Rect::new(200, 40, 100, 160), (300, 200)),
            DockSide::Right
        );
        assert_eq!(
            dock_side(Rect::new(0, 40, 100, 160), (300, 200)),
            DockSide::Left
        );
        let main = Rect::new(100, 100, 300, 200);
        assert!(at_dock_side(
            DockSide::Bottom,
            main,
            Rect::new(100, 308, 300, 100)
        ));
        assert!(!at_dock_side(
            DockSide::Bottom,
            main,
            Rect::new(100, 309, 300, 100)
        ));
        assert!(!at_dock_side(
            DockSide::Bottom,
            main,
            Rect::new(260, 300, 300, 100)
        ));
        assert!(at_dock_side(
            DockSide::Right,
            main,
            Rect::new(398, 120, 100, 150)
        ));
        assert!(at_dock_side(
            DockSide::Left,
            main,
            Rect::new(4, 120, 100, 150)
        ));
        assert!(!at_dock_side(
            DockSide::Left,
            main,
            Rect::new(398, 120, 100, 150)
        ));
    }

    /// BUG-083 (Messa nach Skinwechsel): Der Skinwechsel übernimmt das ablösbare Formular des
    /// neuen Skins – auch wenn im bisherigen die Playlist abgelöst war.
    #[test]
    fn switch_skin_resets_detachable() {
        let dir = std::env::temp_dir().join(format!("jam-bug081-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Fenster.acs5");
        std::fs::write(&file, testskin::acs5_window()).unwrap();
        let mut w = window();
        w.run_menu_command("pl.detach");
        assert!(w.playlist_detached());
        w.switch_skin(&file);
        assert!(!w.playlist_detached(), "neuer Skin beginnt angedockt");
        assert!(w.has_detachable());
        w.frame(testskin::WINDOW_SIZE);
        let y = testskin::WINDOW_TOP + 20;
        w.pointer(PointerEvent::Pressed(30, y, PointerButton::Left));
        assert!(w.playlist_detached(), "nach dem Wechsel abdockbar");
        let _ = std::fs::remove_dir_all(&dir);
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
