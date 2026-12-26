//! Bedienung der Playlist (`skin-list-controls.md` v0.15 §3.7, Testversion 0.3 Schritt U2):
//! Auswahl und Fokus über Zeilen (Gruppenköpfe und Einträge) mit Anker, Umschalt- und
//! Strg-Klick, Tasten, Bildlauf zeilenweise, Zuklappen, Entfernen und Umsortieren per Ziehen.
//!
//! Entfernen und Umsortieren gibt die Liste über die Aktions-Schnittstelle an den Player
//! ([`crate::ActionHandler::remove_entries`], [`crate::ActionHandler::move_entries`]) und legt
//! den Bedienzustand für den erwarteten neuen Inhalt vorab ab; kommt der neue Inhalt, gilt er.

use std::collections::HashMap;

use super::playlist::{playlist_groups, signature, PlRowKind, PlaylistUi, LEFT_BUTTON_COLUMN};
use crate::form::{Form, MouseButton};
use crate::playback::PlaylistData;

/// Taste für die Liste (vom Fenster übersetzt).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKey {
    /// ↑
    Up,
    /// ↓
    Down,
    /// Bild ↑
    PageUp,
    /// Bild ↓
    PageDown,
    /// Pos1
    Home,
    /// Ende
    End,
    /// Eingabe
    Enter,
    /// Entf
    Delete,
    /// Strg+A
    SelectAll,
    /// Auswahl aufheben (Menü `pmMisc`, F6c)
    ClearSelection,
    /// alle verfügbaren Einträge wählen (nicht fehlende; `pmMisc` „Alle aktiven auswählen“)
    SelectAvailable,
    /// aktuellen Titel fokussieren, wählen und zeigen (`pmMisc` „Aktuellen zeigen“)
    ShowCurrent,
}

/// Zustand der Umschalt- und Strg-Taste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// Umschalt
    pub shift: bool,
    /// Strg
    pub ctrl: bool,
}

/// Rückmeldung beim Ziehen in einer Playlist (F6a, BUG-031) [UNBESTÄTIGT, Rückfrage 412]:
/// Einfügelinie vor Eintrag `target` (`len` = am Ende; `None` = Maus außerhalb der Liste) und
/// Anzahl der gezogenen Einträge neben der Maus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlDrag {
    /// Playlist (Knoten)
    pub node: usize,
    /// Einfügestelle
    pub target: Option<usize>,
    /// gezogene Einträge
    pub count: usize,
    /// Mausposition
    pub at: (i32, i32),
}

/// Ergebnis eines Drucks in die Playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::form) struct PlPress {
    /// Darstellung geändert.
    pub changed: bool,
    /// Gedrückter Eintrag (Ziehen zum Umsortieren möglich).
    pub item: Option<usize>,
    /// Auswahl „nur dieser“ erst beim Loslassen ohne Ziehen (Druck auf einen Eintrag einer
    /// Mehrfachauswahl, damit sie gezogen werden kann).
    pub deferred: bool,
}

/// Mindeststrecke (Pixel, senkrecht), ab der ein Druck auf einen Eintrag als Ziehen gilt
/// [UNBESTÄTIGT, Rückfrage 157].
pub const DRAG_THRESHOLD: i32 = 4;

/// Zeilen im Inhalt (Bildlauf 0): Art, Oberkante, Höhe.
struct View {
    rows: Vec<(PlRowKind, i32, i32)>,
    view_h: i32,
    content_h: i32,
    groups: std::sync::Arc<super::playlist::Groups>,
}

impl View {
    fn pos(&self, row: PlRowKind) -> Option<usize> {
        self.rows.iter().position(|r| r.0 == row)
    }

    fn max_scroll(&self) -> i32 {
        (self.content_h - self.view_h).max(0)
    }

    /// Erste und letzte ganz sichtbare Zeile bei Bildlauf `scroll`.
    fn fully_visible(&self, scroll: i32) -> Option<(usize, usize)> {
        let vis: Vec<usize> = (0..self.rows.len())
            .filter(|&k| {
                let (_, y, h) = self.rows[k];
                y >= scroll && y + h <= scroll + self.view_h
            })
            .collect();
        Some((*vis.first()?, *vis.last()?))
    }
}

fn clear(ui: &mut PlaylistUi) {
    ui.selected.iter_mut().for_each(|s| *s = false);
    ui.selected_headers.iter_mut().for_each(|s| *s = false);
}

fn set_row(ui: &mut PlaylistUi, row: PlRowKind, v: bool, groups: &[(String, Vec<usize>)]) {
    match row {
        PlRowKind::Item(k) => {
            if let Some(s) = ui.selected.get_mut(k) {
                *s = v;
            }
        }
        PlRowKind::Header(g) => {
            if let Some(s) = ui.selected_headers.get_mut(g) {
                *s = v;
            }
            // Kopf wählt die ganze Gruppe (§3.7)
            for &k in groups.get(g).map_or(&[][..], |g| &g.1[..]) {
                if let Some(s) = ui.selected.get_mut(k) {
                    *s = v;
                }
            }
        }
    }
}

/// Nur `row` auswählen (Kopf: mit seiner Gruppe), Fokus und Anker auf `row`.
fn select_only(ui: &mut PlaylistUi, row: PlRowKind, groups: &[(String, Vec<usize>)]) {
    clear(ui);
    set_row(ui, row, true, groups);
    ui.focus = Some(row);
    ui.anchor = Some(row);
}

/// Bereich Anker … `row` auswählen (Zeilen in Anzeigereihenfolge), Fokus auf `row`; der
/// Anker bleibt. Ein Kopf im Bereich ist ausgewählt; Einträge einer zugeklappten Gruppe
/// zählen mit ihrem Kopf.
fn select_range(ui: &mut PlaylistUi, row: PlRowKind, view: &View) {
    let to = view.pos(row);
    let from = ui.anchor.and_then(|a| view.pos(a)).or(to);
    let (Some(a), Some(b)) = (from, to) else {
        return;
    };
    clear(ui);
    for k in a.min(b)..=a.max(b) {
        let r = view.rows[k].0;
        match r {
            PlRowKind::Header(g) if ui.collapsed.get(g).copied().unwrap_or(false) => {
                set_row(ui, r, true, &view.groups)
            }
            PlRowKind::Header(g) => {
                if let Some(s) = ui.selected_headers.get_mut(g) {
                    *s = true;
                }
            }
            PlRowKind::Item(_) => set_row(ui, r, true, &view.groups),
        }
    }
    if ui.anchor.is_none() {
        ui.anchor = Some(row);
    }
    ui.focus = Some(row);
}

/// Bildlauf so, dass `row` ganz sichtbar ist (§3.7 [UNBESTÄTIGT]).
fn ensure_visible(ui: &mut PlaylistUi, row: PlRowKind, view: &View) {
    let Some(p) = view.pos(row) else {
        return;
    };
    let (_, y, h) = view.rows[p];
    if y < ui.scroll {
        ui.scroll = y;
    } else if y + h > ui.scroll + view.view_h {
        ui.scroll = y + h - view.view_h;
    }
    ui.scroll = ui.scroll.clamp(0, view.max_scroll());
}

/// Neue Reihenfolge nach `Playlist::move_entries` (jam-playlist): die Einträge `moved` in
/// ihrer Reihenfolge vor die Stelle `to` der alten Liste. Liefert die alten Indizes in neuer
/// Reihenfolge.
pub fn moved_order(len: usize, moved: &[usize], to: usize) -> Vec<usize> {
    let to = to.min(len);
    let before = moved.iter().filter(|&&k| k < to).count();
    let rest: Vec<usize> = (0..len).filter(|k| !moved.contains(k)).collect();
    let at = to - before;
    let mut out = rest[..at].to_vec();
    out.extend_from_slice(moved);
    out.extend_from_slice(&rest[at..]);
    out
}

impl Form {
    fn pl_view(&self, i: usize) -> Option<View> {
        let data = self.pin_source.playlist()?;
        let r = self.nodes[i].rect;
        let scroll = self.playlist_scroll_offset(i);
        let (rows, content_h) = self.playlist_rows(i);
        Some(View {
            rows: rows
                .iter()
                .map(|row| (row.kind, row.y - r.y + scroll, row.h))
                .collect(),
            view_h: r.h,
            content_h,
            groups: self.pl_groups(data),
        })
    }

    /// Schnellsuche (§3.8): den ersten angezeigten Treffer auswählen, fokussieren und
    /// sichtbar machen; ohne Treffer nach oben.
    pub(in crate::form) fn playlist_search_select(&mut self, i: usize) -> bool {
        let Some(view) = self.pl_view(i) else {
            return false;
        };
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        let first = view
            .rows
            .iter()
            .map(|r| r.0)
            .find(|r| matches!(r, PlRowKind::Item(_)));
        match first {
            Some(row) => {
                select_only(&mut ui, row, &view.groups);
                ensure_visible(&mut ui, row, &view);
            }
            None => ui.scroll = 0,
        }
        self.store_ui(i, ui, &before)
    }

    /// Nach dem Leeren der Schnellsuche: Auswahl und Fokus bleiben, die Fokuszeile wird
    /// sichtbar gemacht (§3.8).
    pub(in crate::form) fn playlist_reveal_focus(&mut self, i: usize) -> bool {
        let Some(view) = self.pl_view(i) else {
            return false;
        };
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        if let Some(row) = ui.focus {
            ensure_visible(&mut ui, row, &view);
        }
        self.store_ui(i, ui, &before)
    }

    /// W-6: alle Gruppen zu- (`collapse`) bzw. aufklappen. Ein Fokus auf einem nun verborgenen
    /// Eintrag geht an den Kopf seiner Gruppe; der Bildlauf bleibt in den neuen Grenzen und
    /// zeigt den Fokus. Liefert, ob neu zu zeichnen ist.
    pub(in crate::form) fn playlist_collapse_all(&mut self, i: usize, collapse: bool) -> bool {
        let Some(view) = self.pl_view(i) else {
            return false;
        };
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        ui.collapsed.fill(collapse);
        if collapse {
            if let Some(g) = ui
                .focused_item()
                .and_then(|k| view.groups.iter().position(|(_, e)| e.contains(&k)))
            {
                ui.focus = Some(PlRowKind::Header(g));
            }
        }
        let changed = self.store_ui(i, ui, &before);
        let Some(view) = self.pl_view(i) else {
            return changed;
        };
        let mid = self.playlist_ui(i);
        let mut ui = mid.clone();
        ui.scroll = ui.scroll.clamp(0, view.max_scroll());
        if let Some(row) = ui.focus {
            ensure_visible(&mut ui, row, &view);
        }
        self.store_ui(i, ui, &mid) || changed
    }

    /// Genau die Einträge `items` auswählen, Fokus und Anker auf den ersten, sichtbar machen
    /// (H4: nach Rückgängig/Wiederholen); leer = Auswahl unverändert. Liefert, ob neu zu
    /// zeichnen ist.
    pub(in crate::form) fn playlist_select_items(&mut self, i: usize, items: &[usize]) -> bool {
        let Some(&first) = items.first() else {
            return false;
        };
        let Some(view) = self.pl_view(i) else {
            return false;
        };
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        clear(&mut ui);
        for &k in items {
            set_row(&mut ui, PlRowKind::Item(k), true, &view.groups);
        }
        let row = PlRowKind::Item(first);
        ui.focus = Some(row);
        ui.anchor = Some(row);
        ensure_visible(&mut ui, row, &view);
        self.store_ui(i, ui, &before)
    }

    fn store_ui(&mut self, i: usize, ui: PlaylistUi, before: &PlaylistUi) -> bool {
        let changed = ui != *before;
        self.playlist_ui.insert(i, ui);
        changed
    }

    /// Ändert Fensterfokus (Farben `…Inactive`, kein Fokusrahmen ohne Fokus; Rückfrage 156),
    /// auch in eingebetteten Formularen. Liefert, ob neu zu zeichnen ist.
    pub fn set_list_active(&mut self, active: bool) -> bool {
        let mut changed =
            self.list_active != active && (0..self.nodes.len()).any(|k| self.is_playlist(k));
        self.list_active = active;
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            changed |= d.form.set_list_active(active);
        }
        changed
    }

    /// Fläche des Auf-/Zuklappknopfs in einer Kopfzeile: x-Bereich relativ zur Liste.
    fn pl_button_span(&self, i: usize) -> Option<(i32, i32)> {
        let (_, _, w, _) = self.pl_img(i, "HeaderExpandButtons")?;
        let (_, right) = self.pl_button(i);
        let r = self.nodes[i].rect;
        let bx = if right {
            r.w - 6 - w
        } else {
            6 + (LEFT_BUTTON_COLUMN - w).max(0) / 2
        };
        Some((bx, bx + w))
    }

    /// Zeile unter (`x`, `y`); `Err(())` = in der Liste, aber unter der letzten Zeile.
    fn pl_row_at(&self, i: usize, x: i32, y: i32) -> Option<Result<PlRowKind, ()>> {
        let r = self.nodes[i].rect;
        if !r.contains(x, y) {
            return None;
        }
        let (rows, _) = self.playlist_rows(i);
        Some(
            rows.iter()
                .find(|row| y >= row.y && y < row.y + row.h)
                .map(|row| row.kind)
                .ok_or(()),
        )
    }

    /// Druck in die Playlist (§3.7, Tabelle „Maus“). Rechts: wählt nur (das Menü folgt in U3).
    pub(in crate::form) fn playlist_press(
        &mut self,
        i: usize,
        x: i32,
        y: i32,
        button: MouseButton,
        m: Modifiers,
    ) -> PlPress {
        let mut out = PlPress {
            changed: false,
            item: None,
            deferred: false,
        };
        let Some(view) = self.pl_view(i) else {
            return out;
        };
        let Some(hit) = self.pl_row_at(i, x, y) else {
            return out;
        };
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        match hit {
            // unter der letzten Zeile: keine Auswahl, kein Fokusrahmen
            Err(()) => {
                if button == MouseButton::Left {
                    clear(&mut ui);
                    ui.focus = None;
                    ui.anchor = None;
                }
            }
            Ok(PlRowKind::Header(g)) => {
                let rx = x - self.nodes[i].rect.x;
                let on_button = self
                    .pl_button_span(i)
                    .is_some_and(|(a, b)| rx >= a && rx < b);
                if on_button && button == MouseButton::Left {
                    // zu- bzw. aufklappen; Auswahl und Fokus bleiben (ein Fokus auf einem
                    // verborgenen Eintrag geht an den Kopf)
                    if let Some(c) = ui.collapsed.get_mut(g) {
                        *c = !*c;
                        let hidden = *c;
                        if hidden
                            && ui
                                .focused_item()
                                .is_some_and(|k| view.groups[g].1.contains(&k))
                        {
                            ui.focus = Some(PlRowKind::Header(g));
                        }
                    }
                } else {
                    self.pl_select_click(&mut ui, PlRowKind::Header(g), button, m, &view);
                    // F6a (BUG-031): Kopf ziehen verschiebt die ganze Gruppe (Album)
                    if button == MouseButton::Left && !m.shift && !m.ctrl {
                        out.item = view.groups.get(g).and_then(|g| g.1.first().copied());
                    }
                }
            }
            Ok(PlRowKind::Item(k)) => {
                let row = PlRowKind::Item(k);
                let multi = ui.selected.iter().filter(|&&s| s).count() > 1;
                if button == MouseButton::Left
                    && !m.shift
                    && !m.ctrl
                    && multi
                    && ui.is_selected(row)
                {
                    // Mehrfachauswahl bleibt bis zum Loslassen (Ziehen der Auswahl)
                    ui.focus = Some(row);
                    out.deferred = true;
                } else {
                    self.pl_select_click(&mut ui, row, button, m, &view);
                }
                if button == MouseButton::Left && !m.shift && !m.ctrl {
                    out.item = Some(k);
                }
            }
        }
        out.changed = self.store_ui(i, ui, &before);
        out
    }

    fn pl_select_click(
        &self,
        ui: &mut PlaylistUi,
        row: PlRowKind,
        button: MouseButton,
        m: Modifiers,
        view: &View,
    ) {
        if button == MouseButton::Right {
            // Rechtsklick: nur dieser (§3.7); eine bestehende Auswahl, die ihn enthält, bleibt
            // [UNBESTÄTIGT, Rückfrage 157]
            if !ui.is_selected(row) {
                select_only(ui, row, &view.groups);
            } else {
                ui.focus = Some(row);
            }
        } else if m.shift {
            select_range(ui, row, view);
        } else if m.ctrl {
            let v = !ui.is_selected(row);
            set_row(ui, row, v, &view.groups);
            ui.focus = Some(row);
            ui.anchor = Some(row);
        } else {
            select_only(ui, row, &view.groups);
        }
    }

    /// Loslassen nach einem Druck auf Eintrag `item` bei `y0`: Ziehen (Strecke ≥
    /// [`DRAG_THRESHOLD`]) verschiebt die Auswahl (bzw. den Eintrag) vor bzw. hinter die Zeile
    /// unter der Maus (obere bzw. untere Hälfte, §3.7 [UNBESTÄTIGT, Rückfrage 157]); sonst
    /// wird eine aufgeschobene Auswahl („nur dieser“) nachgeholt. Liefert (neu zeichnen,
    /// an den Player gegeben).
    pub(in crate::form) fn playlist_release(
        &mut self,
        i: usize,
        item: usize,
        deferred: bool,
        y0: i32,
        x: i32,
        y: i32,
    ) -> (bool, bool) {
        let Some(view) = self.pl_view(i) else {
            return (false, false);
        };
        self.pl_drag = None;
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        if (y - y0).abs() < DRAG_THRESHOLD {
            if deferred {
                select_only(&mut ui, PlRowKind::Item(item), &view.groups);
            }
            return (self.store_ui(i, ui, &before), false);
        }
        let Some(data) = self.pin_source.playlist() else {
            return (false, false);
        };
        let len = data.entries.len();
        let target = self.pl_drop_target(i, x, y);
        let moved = self.playlist_drag_items(i, item);
        let order = moved_order(len, &moved, target);
        if order.iter().copied().eq(0..len) {
            if deferred {
                select_only(&mut ui, PlRowKind::Item(item), &view.groups);
            }
            return (self.store_ui(i, ui, &before), false);
        }
        let done = self
            .actions
            .as_ref()
            .is_some_and(|a| a.move_entries(&moved, target));
        self.scripts_log(format!(
            "Playlist: {} Eintrag/Einträge vor Stelle {} verschoben{}",
            moved.len(),
            target + 1,
            if done { "" } else { " (nicht ausgeführt)" }
        ));
        if !done {
            return (false, false);
        }
        // Zustand für den neuen Inhalt: die verschobenen ausgewählt, Fokus auf dem gezogenen
        let new_of: HashMap<usize, usize> = order
            .iter()
            .enumerate()
            .map(|(new, &old)| (old, new))
            .collect();
        let focus = new_of.get(&item).copied();
        let selected: Vec<usize> = moved
            .iter()
            .filter_map(|k| new_of.get(k).copied())
            .collect();
        self.pl_predict(i, &order, &selected, focus.map(PlRowKind::Item), &ui);
        (true, true)
    }

    /// Bedienzustand für den erwarteten Inhalt nach einer eigenen Änderung ablegen: neue
    /// Liste = alte Einträge `order` (alte Indizes), ausgewählt `selected` (neue Indizes),
    /// Fokus `focus`; zugeklappte Gruppen und Bildlauf bleiben (Gruppen nach Name).
    fn pl_predict(
        &mut self,
        i: usize,
        order: &[usize],
        selected: &[usize],
        focus: Option<PlRowKind>,
        old: &PlaylistUi,
    ) {
        let Some(data) = self.pin_source.playlist() else {
            return;
        };
        let old_groups = self.pl_groups(data);
        let new = PlaylistData {
            entries: order.iter().map(|&k| data.entries[k].clone()).collect(),
            current: data
                .current
                .and_then(|c| order.iter().position(|&k| k == c)),
            missing_text: data.missing_text.clone(),
            radio_group: data.radio_group.clone(),
            group_by_album: data.group_by_album,
            album_with_artist: data.album_with_artist,
        };
        let groups = playlist_groups(&new);
        // H3: erste Gruppe je Name über eine Tabelle (vorher quadratisch in den Gruppen)
        let mut first: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for (g, (n, _)) in old_groups.iter().enumerate() {
            first.entry(n.as_str()).or_insert(g);
        }
        let collapsed: Vec<bool> = groups
            .iter()
            .map(|(name, _)| {
                first
                    .get(name.as_str())
                    .and_then(|&g| old.collapsed.get(g).copied())
                    .unwrap_or(false)
            })
            .collect();
        let mut sel = vec![false; new.entries.len()];
        for &k in selected {
            if let Some(s) = sel.get_mut(k) {
                *s = true;
            }
        }
        let ui = PlaylistUi {
            sig: signature(&new),
            selected: sel,
            selected_headers: vec![false; groups.len()],
            focus,
            anchor: focus,
            collapsed,
            scroll: old.scroll,
        };
        self.playlist_ui.insert(i, ui);
    }

    /// Doppelklick auf einen Eintrag: nur dieser ausgewählt und fokussiert, spielt ihn (§3.7).
    pub(in crate::form) fn playlist_double_click(&mut self, i: usize, x: i32, y: i32) -> bool {
        let Some(Ok(PlRowKind::Item(k))) = self.pl_row_at(i, x, y) else {
            return false;
        };
        self.pl_play(i, k);
        true
    }

    /// Eintrag `k` abspielen; danach nur dieser ausgewählt und fokussiert.
    fn pl_play(&mut self, i: usize, k: usize) -> bool {
        if let Some(view) = self.pl_view(i) {
            let mut ui = self.playlist_ui(i);
            select_only(&mut ui, PlRowKind::Item(k), &view.groups);
            ensure_visible(&mut ui, PlRowKind::Item(k), &view);
            self.playlist_ui.insert(i, ui);
        }
        let done = self.actions.as_ref().is_some_and(|a| a.play_entry(k));
        self.scripts_log(format!(
            "Playlist: Eintrag {} abspielen{}",
            k + 1,
            if done { "" } else { " (nicht ausgeführt)" }
        ));
        done
    }

    /// Mausrad: eine Zeile (Kopf oder Eintrag) je Raste, die oberste sichtbare Zeile beginnt
    /// bündig (§3.7); positiv = nach oben. Begrenzt auf den Inhalt.
    pub(in crate::form) fn playlist_scroll(&mut self, i: usize, notches: f64) -> bool {
        let Some(view) = self.pl_view(i) else {
            return false;
        };
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        let cur = self.playlist_scroll_offset(i);
        let tops: Vec<i32> = view.rows.iter().map(|r| r.1).collect();
        if tops.is_empty() {
            return false;
        }
        // Index der obersten (ggf. angeschnittenen) Zeile
        let top = tops.iter().rposition(|&t| t <= cur).unwrap_or(0) as i64;
        let n = notches.round() as i64;
        let to_idx = (top - n).clamp(0, tops.len() as i64 - 1) as usize;
        // nach oben mit angeschnittener Zeile: erst bündig auf diese
        let to = if n > 0 && tops[top as usize] < cur {
            tops[(top - n + 1).clamp(0, tops.len() as i64 - 1) as usize]
        } else {
            tops[to_idx]
        };
        ui.scroll = to.clamp(0, view.max_scroll());
        self.store_ui(i, ui, &before)
    }

    /// Bildlauf auf `scroll` Pixel setzen (Bildlaufleiste), begrenzt auf den Inhalt.
    pub fn playlist_scroll_to(&mut self, i: usize, scroll: i32) -> bool {
        let Some(view) = self.pl_view(i) else {
            return false;
        };
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        ui.scroll = scroll.clamp(0, view.max_scroll());
        self.store_ui(i, ui, &before)
    }

    /// Taste für die Playlist `i` (§3.7, Tabelle „Tasten“). Liefert (neu zeichnen, an den
    /// Player gegeben).
    pub fn playlist_key(&mut self, i: usize, key: ListKey, m: Modifiers) -> (bool, bool) {
        let Some(view) = self.pl_view(i) else {
            return (false, false);
        };
        if view.rows.is_empty() {
            return (false, false);
        }
        let before = self.playlist_ui(i);
        let mut ui = before.clone();
        let last = view.rows.len() - 1;
        let pos = ui.focus.and_then(|f| view.pos(f));
        let go = |ui: &mut PlaylistUi, p: usize, shift: bool| {
            let row = view.rows[p].0;
            if shift {
                select_range(ui, row, &view);
            } else {
                select_only(ui, row, &view.groups);
            }
        };
        match key {
            ListKey::Up | ListKey::Down => {
                let p = match (key, pos) {
                    (ListKey::Down, Some(p)) => (p + 1).min(last),
                    (ListKey::Up, Some(p)) => p.saturating_sub(1),
                    _ => 0,
                };
                go(&mut ui, p, m.shift);
                ensure_visible(&mut ui, view.rows[p].0, &view);
            }
            ListKey::Home => {
                go(&mut ui, 0, m.shift);
                ensure_visible(&mut ui, view.rows[0].0, &view);
            }
            ListKey::End => {
                go(&mut ui, last, m.shift);
                ensure_visible(&mut ui, view.rows[last].0, &view);
            }
            ListKey::PageDown | ListKey::PageUp => {
                let down = key == ListKey::PageDown;
                let scroll = self.playlist_scroll_offset(i);
                ui.scroll = scroll;
                let Some((first, lastv)) = view.fully_visible(scroll) else {
                    return (false, false);
                };
                let edge = if down { lastv } else { first };
                let at_edge = pos.is_some_and(|p| if down { p >= edge } else { p <= edge });
                let p = if at_edge {
                    // zweiter Druck: eine Seite weiter [UNBESTÄTIGT]
                    let to = if down {
                        scroll + view.view_h
                    } else {
                        scroll - view.view_h
                    };
                    ui.scroll = to.clamp(0, view.max_scroll());
                    match view.fully_visible(ui.scroll) {
                        Some((f, l)) => {
                            if down {
                                l
                            } else {
                                f
                            }
                        }
                        None => edge,
                    }
                } else {
                    edge
                };
                go(&mut ui, p, m.shift);
            }
            ListKey::Enter => {
                let k = match ui.focus {
                    Some(PlRowKind::Item(k)) => Some(k),
                    Some(PlRowKind::Header(g)) => {
                        view.groups.get(g).and_then(|g| g.1.first().copied())
                    }
                    None => None,
                };
                if let Some(k) = k {
                    let acted = self.pl_play(i, k);
                    return (true, acted);
                }
            }
            ListKey::SelectAll => {
                ui.selected.iter_mut().for_each(|s| *s = true);
                ui.selected_headers.iter_mut().for_each(|s| *s = true);
            }
            ListKey::ClearSelection => {
                ui.selected.iter_mut().for_each(|s| *s = false);
                ui.selected_headers.iter_mut().for_each(|s| *s = false);
            }
            ListKey::SelectAvailable => {
                let missing: Vec<bool> = self
                    .pin_source
                    .playlist()
                    .map(|d| d.entries.iter().map(|e| e.missing).collect())
                    .unwrap_or_default();
                for (k, s) in ui.selected.iter_mut().enumerate() {
                    *s = !missing.get(k).copied().unwrap_or(false);
                }
                ui.selected_headers.iter_mut().for_each(|s| *s = false);
            }
            ListKey::ShowCurrent => {
                let Some(c) = self.pin_source.playlist().and_then(|d| d.current) else {
                    return (false, false);
                };
                let row = PlRowKind::Item(c);
                if view.pos(row).is_none() {
                    return (false, false);
                }
                select_only(&mut ui, row, &view.groups);
                ensure_visible(&mut ui, row, &view);
            }
            ListKey::Delete => return self.pl_delete(i, &ui),
        }
        (self.store_ui(i, ui, &before), false)
    }

    /// Entf: ausgewählte Einträge entfernen; Fokus und Auswahl danach auf dem Eintrag an der
    /// Stelle des ersten entfernten (am Ende: auf dem letzten) (§3.7).
    fn pl_delete(&mut self, i: usize, ui: &PlaylistUi) -> (bool, bool) {
        let gone = ui.selected_items();
        let Some(&first) = gone.first() else {
            return (false, false);
        };
        let Some(len) = self.pin_source.playlist().map(|d| d.entries.len()) else {
            return (false, false);
        };
        let done = self
            .actions
            .as_ref()
            .is_some_and(|a| a.remove_entries(&gone));
        self.scripts_log(format!(
            "Playlist: {} Eintrag/Einträge entfernen{}",
            gone.len(),
            if done { "" } else { " (nicht ausgeführt)" }
        ));
        if !done {
            return (false, false);
        }
        let order: Vec<usize> = (0..len).filter(|k| !gone.contains(k)).collect();
        let focus = (!order.is_empty()).then(|| first.min(order.len() - 1));
        let sel: Vec<usize> = focus.into_iter().collect();
        self.pl_predict(i, &order, &sel, focus.map(PlRowKind::Item), ui);
        (true, true)
    }

    /// Eintrag einer sichtbaren Playlist unter (`x`, `y`), auch in eingebetteten Formularen;
    /// Kopfzeilen von Gruppen zählen nicht (Schnellinfo, V3).
    pub fn playlist_item_at(&self, x: i32, y: i32) -> Option<usize> {
        let own = (0..self.nodes.len())
            .filter(|&k| self.is_playlist(k) && self.nodes[k].visible)
            .find_map(|k| self.playlist_entry_at(k, x, y));
        own.or_else(|| {
            self.docked
                .iter()
                .find_map(|d| d.form.playlist_item_at(x, y))
        })
    }

    /// Einfügestelle beim Ziehen in Playlist `i` (Maus über bzw. ober-/unterhalb der Liste):
    /// obere Hälfte eines Eintrags davor, untere danach, Gruppenkopf vor dem ersten Eintrag
    /// der Gruppe, sonst ans Ende.
    pub(in crate::form) fn pl_drop_target(&self, i: usize, x: i32, y: i32) -> usize {
        let len = self.pin_source.playlist().map_or(0, |d| d.entries.len());
        let Some(view) = self.pl_view(i) else {
            return len;
        };
        let r = self.nodes[i].rect;
        match self.pl_row_at(i, x, y.clamp(r.y, r.bottom() - 1)) {
            Some(Ok(PlRowKind::Item(t))) => {
                let (rows, _) = self.playlist_rows(i);
                let row = rows.iter().find(|row| row.kind == PlRowKind::Item(t));
                let lower = row.is_some_and(|row| y >= row.y + row.h / 2);
                t + usize::from(lower)
            }
            Some(Ok(PlRowKind::Header(g))) => view
                .groups
                .get(g)
                .and_then(|g| g.1.first().copied())
                .unwrap_or(0),
            _ => len,
        }
    }

    /// Gezogene Einträge nach einem Druck auf `item`: die Auswahl, wenn er dazugehört, sonst
    /// nur er.
    pub(in crate::form) fn playlist_drag_items(&self, i: usize, item: usize) -> Vec<usize> {
        let ui = self.playlist_ui(i);
        if ui.is_selected(PlRowKind::Item(item)) {
            ui.selected_items()
        } else {
            vec![item]
        }
    }

    /// Maus bewegt bei gedrücktem Eintrag `item` (Druck bei `y0`): ab [`DRAG_THRESHOLD`]
    /// Rückmeldung zeigen (Einfügelinie, Anzahl; BUG-031). Liefert, ob neu zu zeichnen ist.
    pub(in crate::form) fn playlist_drag_move(
        &mut self,
        i: usize,
        item: usize,
        y0: i32,
        x: i32,
        y: i32,
    ) -> bool {
        let next = if (y - y0).abs() < DRAG_THRESHOLD && self.pl_drag.is_none() {
            None
        } else {
            let inside = self.nodes[i].rect.contains(x, y);
            Some(PlDrag {
                node: i,
                target: inside.then(|| self.pl_drop_target(i, x, y)),
                count: self.playlist_drag_items(i, item).len(),
                at: (x, y),
            })
        };
        let changed = next != self.pl_drag;
        self.pl_drag = next;
        changed
    }

    /// Rückmeldung beim Ziehen beenden (Loslassen, Abbruch).
    pub(in crate::form) fn playlist_drag_end(&mut self) -> bool {
        self.pl_drag.take().is_some()
    }

    /// Rückmeldung beim Ziehen (auch in eingebetteten Formularen): Einfügestelle und Anzahl.
    pub fn playlist_drag(&self) -> Option<(Option<usize>, usize)> {
        self.pl_drag.map(|d| (d.target, d.count)).or_else(|| {
            self.docked
                .iter()
                .chain(self.undocked.iter())
                .find_map(|d| d.form.playlist_drag())
        })
    }

    /// Einfügestelle in einer sichtbaren Playlist unter (`x`, `y`), auch in eingebetteten
    /// Formularen (Ablegen aus der Bibliothek, W2): obere Hälfte eines Eintrags davor, untere
    /// danach, Gruppenkopf vor dem ersten Eintrag der Gruppe, freie Fläche ans Ende. `None`
    /// außerhalb jeder Playlist.
    pub fn playlist_drop_index(&self, x: i32, y: i32) -> Option<usize> {
        let own = (0..self.nodes.len())
            .filter(|&k| self.is_playlist(k) && self.nodes[k].visible)
            .find_map(|k| {
                let len = self.pin_source.playlist().map_or(0, |d| d.entries.len());
                let (rows, _) = self.playlist_rows(k);
                Some(match self.pl_row_at(k, x, y)? {
                    Ok(PlRowKind::Item(t)) => {
                        let row = rows.iter().find(|row| row.kind == PlRowKind::Item(t));
                        t + usize::from(row.is_some_and(|row| y >= row.y + row.h / 2))
                    }
                    Ok(PlRowKind::Header(g)) => self
                        .pin_source
                        .playlist()
                        .map(|d| self.pl_groups(d))
                        .and_then(|gs| gs.get(g).and_then(|g| g.1.first().copied()))
                        .unwrap_or(len),
                    Err(()) => len,
                })
            });
        own.or_else(|| {
            self.docked
                .iter()
                .find_map(|d| d.form.playlist_drop_index(x, y))
        })
    }

    /// Erste sichtbare Playlist (für Tasten): Weg über eingebettete Formulare und Knoten.
    pub fn key_playlist(&self) -> Option<(Vec<usize>, usize)> {
        if let Some(k) = (0..self.nodes.len()).find(|&k| {
            self.is_playlist(k) && self.nodes[k].visible && !self.nodes[k].rect.is_empty()
        }) {
            return Some((Vec::new(), k));
        }
        for d in &self.docked {
            if let Some((mut path, k)) = d.form.key_playlist() {
                path.insert(0, d.node);
                return Some((path, k));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_order_like_playlist() {
        // Eintrag 1 auf die untere Hälfte von Eintrag 4 → vor Stelle 5 (Testfall 28)
        assert_eq!(moved_order(5, &[0], 4), [1, 2, 3, 0, 4]);
        // nach oben
        assert_eq!(moved_order(5, &[3], 1), [0, 3, 1, 2, 4]);
        // Mehrfachauswahl in ihrer Reihenfolge, ans Ende
        assert_eq!(moved_order(5, &[0, 2], 5), [1, 3, 4, 0, 2]);
        // an die eigene Stelle: unverändert
        assert_eq!(moved_order(5, &[2], 3), [0, 1, 2, 3, 4]);
    }
}
