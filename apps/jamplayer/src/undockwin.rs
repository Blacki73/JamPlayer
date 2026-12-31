//! BUG-137 Teil 2 (`skin-kompatibilitaet.md` §3, Antwort 570): eigene Fenster für Formulare,
//! die ein Skript abdockt (`FindObject('<Formular>').Undock`), außer der ablösbaren Playlist
//! (die hat ihr Fenster in `winlayout`). Wie beim Abdocken per Maus bleibt das Formular Teil
//! des Hauptformulars (`Form::undocked_form`) und wird in einem eigenen Fenster gezeichnet.
//!
//! - **Größe:** Rechteck des Dock-Bereichs beim Abdocken plus `ContentExtends` (die Ränder, die
//!   das Formular um seinen Inhalt legt; Charm 478×524 → 496×542), mindestens die
//!   Mindestgröße des Formulars (`Form::undocked_window_size`).
//! - **Lage:** mittig über dem Hauptfenster, ganz im Arbeitsbereich; eine gemerkte Lage (und
//!   Größe) des Fensters hat Vorrang [Vorschlag des Spec-Teams].
//! - **Schließen** (Fensterverwaltung oder `<Formular>.Visible` aus dem Skin) blendet nur aus;
//!   das Formular bleibt abgedockt. `Dock` schließt das Fenster und merkt Lage und Größe.
//! - **Gemerkt** je Skin wie die eigenen Fenster des Skins (`skin_windows`, mit Größe).

use jam_render::dock::{self, EdgeHit, Insets};
use jam_render::window::{ExtraSpec, PointerEvent, Reaction};
use jam_render::Surface;
use jam_session::state::SkinWindow;

use super::winlayout::{allowed, clamp_to};
use super::{form_pointer, FormWindow};

/// Erster Schlüssel der Fenster abgedockter Formulare (Fenster Nr. k: `UNDOCK_KEY0 + k`).
pub const UNDOCK_KEY0: u64 = 200;
/// Höchstzahl solcher Fenster.
const MAX_UNDOCK: u64 = 50;

/// Ist `key` der Schlüssel eines solchen Fensters?
pub fn is_undock_key(key: u64) -> bool {
    (UNDOCK_KEY0..UNDOCK_KEY0 + MAX_UNDOCK).contains(&key)
}

/// Fenster eines per Skript abgedockten Formulars.
#[derive(Debug, Clone, PartialEq)]
pub struct UndockWin {
    /// Name des Formulars
    pub name: String,
    /// sichtbar (Schließen blendet nur aus)
    pub open: bool,
    /// Lage (Bildschirm)
    pub pos: Option<(i32, i32)>,
    /// Größe
    pub size: (u32, u32),
    /// Bildzähler
    pub generation: u64,
    /// durchsichtiger Rand des letzten Bilds
    pub insets: Insets,
}

fn stem(s: &str) -> String {
    jam_skin_format::strip_extension(s.trim()).to_ascii_lowercase()
}

impl FormWindow {
    /// Index des Fensters zum Formular `form`.
    pub(super) fn undock_index(&self, form: &str) -> Option<usize> {
        self.undock_wins
            .iter()
            .position(|u| stem(&u.name) == stem(form))
    }

    /// Fenster zum Schlüssel `key`.
    fn undock_at(&self, key: u64) -> Option<&UndockWin> {
        self.undock_wins.get(key.checked_sub(UNDOCK_KEY0)? as usize)
    }

    /// Gemerkter Zustand des Fensters zum Formular `form` (dieser Skin).
    fn undock_saved(&self, form: &str) -> Option<SkinWindow> {
        let k = self.skin_key()?;
        self.skin_windows
            .get(&k)?
            .iter()
            .find(|(n, _)| stem(n) == stem(form))
            .map(|(_, s)| *s)
    }

    /// Lage und Größe des Fensters in den gemerkten Zustand des Skins schreiben.
    fn undock_remember(&mut self, u: &UndockWin) {
        let Some(k) = self.skin_key() else {
            return;
        };
        self.skin_windows.entry(k).or_default().insert(
            u.name.clone(),
            SkinWindow {
                open: u.open,
                pos: u.pos,
                size: Some(u.size),
            },
        );
    }

    /// Das Formular `form` wurde im Hauptformular abgedockt: Fenster anlegen (gemerkte Lage
    /// und Größe, sonst Größe nach Antwort 570, mittig über dem Hauptfenster) und zeigen.
    pub(super) fn undock_opened(&mut self, form: &str) {
        let Some(f) = self.form.undocked_form(form) else {
            return;
        };
        let name = f.name().to_owned();
        let fresh = self
            .form
            .undocked_window_size(&name)
            .unwrap_or_else(|| f.initial_size());
        let saved = self.undock_saved(&name);
        let size = clamp_to(f, saved.and_then(|s| s.size).unwrap_or(fresh));
        let pos = saved
            .and_then(|s| s.pos)
            .unwrap_or_else(|| self.skin_window_first_pos(size));
        let generation = self
            .undock_wins
            .iter()
            .map(|u| u.generation)
            .max()
            .unwrap_or(0)
            + 1;
        let win = UndockWin {
            name,
            open: true,
            pos: Some(pos),
            size,
            generation,
            insets: Insets::default(),
        };
        match self.undock_index(form) {
            Some(k) => self.undock_wins[k] = win,
            None => self.undock_wins.push(win),
        }
        // BUG-137 Nachtrag (b): abgedockte Bibliothek mit ihren Daten
        if self.ml_undocked_name().is_some() {
            self.forms.ml.invalidate();
            self.update();
        }
    }

    /// Das Formular `form` wurde wieder angedockt: Fenster entfernen, Lage und Größe merken.
    pub(super) fn undock_closed_by_dock(&mut self, form: &str) {
        if let Some(k) = self.undock_index(form) {
            let u = self.undock_wins.remove(k);
            self.undock_remember(&u);
        }
    }

    /// Fenster zeigen bzw. ausblenden (Skin: `<Formular>.Visible`); `true` bei Änderung.
    pub(super) fn set_undock_open(&mut self, form: &str, open: bool) -> bool {
        let Some(u) = self
            .undock_index(form)
            .and_then(|k| self.undock_wins.get_mut(k))
        else {
            return false;
        };
        if u.open == open {
            return false;
        }
        u.open = open;
        u.generation += 1;
        true
    }

    /// Ist das Fenster zum Formular `form` sichtbar? `None` ohne Fenster.
    pub(super) fn undock_open(&self, form: &str) -> Option<bool> {
        self.undock_index(form).map(|k| self.undock_wins[k].open)
    }

    /// Alle Fenster neu zeichnen (nach Änderungen am Hauptformular).
    pub(super) fn undock_touch(&mut self) {
        for u in &mut self.undock_wins {
            u.generation += 1;
        }
    }

    /// Fensterliste.
    pub(super) fn undock_specs(&self) -> Vec<ExtraSpec> {
        self.undock_wins
            .iter()
            .enumerate()
            .filter(|(_, u)| u.open)
            .filter_map(|(k, u)| {
                let f = self.form.undocked_form(&u.name)?;
                let shown = f
                    .form_property("DisplayName")
                    .map(|d| f.localize(d))
                    .filter(|d| !d.trim().is_empty())
                    .unwrap_or_else(|| u.name.clone());
                Some(ExtraSpec {
                    key: UNDOCK_KEY0 + k as u64,
                    title: format!("{shown} – {}", self.title),
                    size: u.size,
                    pos: u.pos,
                    generation: u.generation,
                    min_size: f.min_size(),
                    max_size: f.max_size(),
                    ..ExtraSpec::default()
                })
            })
            .collect()
    }

    /// Bild des Fensters `key`.
    pub(super) fn undock_render(&mut self, key: u64, size: (u32, u32)) -> Option<Surface> {
        let k = key.checked_sub(UNDOCK_KEY0)? as usize;
        let name = self.undock_wins.get(k).filter(|u| u.open)?.name.clone();
        let f = self.form.undocked_form_mut(&name)?;
        let size = clamp_to(f, size);
        f.layout(size);
        let mut s = Surface::for_ui(size.0, size.1)?;
        f.render(&mut s);
        let insets = dock::visible_insets(&s);
        if let Some(u) = self.undock_wins.get_mut(k) {
            u.size = size;
            u.insets = insets;
        }
        Some(s)
    }

    /// Mausereignis im Fenster `key` (wie im abgelösten Playlist-Fenster).
    pub(super) fn undock_pointer(&mut self, key: u64, event: PointerEvent) -> Reaction {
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
        let Some(name) = self
            .undock_at(key)
            .filter(|u| u.open)
            .map(|u| u.name.clone())
        else {
            return Reaction::default();
        };
        // BUG-137 Nachtrag (b): die Bibliothek bedient der Listen-Controller (wie im
        // Bibliotheksfenster bzw. eingebettet)
        if self.ml_undocked_name().as_deref() == Some(name.as_str()) {
            let r = self.ml_pointer(event);
            if r.redraw {
                self.undock_touch();
            }
            return r;
        }
        let Some(f) = self.form.undocked_form_mut(&name) else {
            return Reaction::default();
        };
        let resp = form_pointer(f, event);
        let errors = f.take_script_errors();
        let search = self.sync_search();
        self.visual_mode_changed(resp.visual_mode);
        if resp.redraw || search {
            if let Some(u) = self
                .undock_index(&name)
                .and_then(|k| self.undock_wins.get_mut(k))
            {
                u.generation += 1;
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
            self.menu_request = Some((req, Some(key)));
            r.start_drag = false;
        }
        for e in errors {
            eprintln!("Skriptfehler: {e}");
        }
        r
    }

    /// Schließen durch die Fensterverwaltung: nur ausblenden (Antwort 570).
    pub(super) fn undock_window_closed(&mut self, key: u64) -> Reaction {
        let Some(name) = self.undock_at(key).map(|u| u.name.clone()) else {
            return Reaction::default();
        };
        Reaction {
            redraw: self.set_undock_open(&name, false),
            ..Reaction::default()
        }
    }

    /// Lage merken.
    pub(super) fn undock_moved(&mut self, key: u64, pos: (i32, i32)) {
        if let Some(u) = key
            .checked_sub(UNDOCK_KEY0)
            .and_then(|k| self.undock_wins.get_mut(k as usize))
        {
            u.pos = Some(pos);
        }
    }

    /// Griffzone (Größe frei nach den Grenzen des Formulars).
    pub(super) fn undock_edge_hit(&self, key: u64, x: i32, y: i32) -> Option<EdgeHit> {
        let u = self.undock_at(key).filter(|u| u.open)?;
        let f = self.form.undocked_form(&u.name)?;
        dock::edge_hit(u.size, u.insets, x, y, allowed(f.min_size(), f.max_size()))
    }

    /// Durchsichtiger Rand.
    pub(super) fn undock_insets(&self, key: u64) -> Insets {
        self.undock_at(key).map(|u| u.insets).unwrap_or_default()
    }
}
