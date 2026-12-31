//! Maus-Eingabe (`ui-behaviour.md` v0.1, Testversion T3): Treffertest über alle eingebetteten
//! Formulare, Knöpfe und Umschalter (§2.2), Schieberegler und `SeekBar` (§2.3), Verschieben des
//! Fensters auf freien Flächen (§1).
//!
//! Die Koordinaten sind Pixel relativ zum Fenster des obersten Formulars. Das Formular führt
//! Aktionen über die Aktions-Schnittstelle aus ([`Form::set_action_handler`]); was das Fenster
//! tun muss (neu zeichnen, verschieben), meldet [`PointerResponse`].

use jam_render::Rect;

use super::{is_button_class, Form, ListKey, MenuRequest, Modifiers, MouseButton, Node, NodeKind};

/// Mauszustand eines Knopfs: Index des Einzelbilds in der Gruppe (`ui-behaviour.md` §2.2,
/// `skin-data-providers.md` §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseLook {
    /// Einzelbild 0
    #[default]
    Normal = 0,
    /// Einzelbild 1 (Maus darüber)
    Hover = 1,
    /// Einzelbild 2 (gedrückt)
    Pressed = 2,
}

/// Getroffenes Steuerelement: `forms` = Dock-Bereiche (Knotenindizes) vom obersten Formular
/// bis zum Formular des Elements, `node` = Index im Formular des Elements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitTarget {
    /// Weg über eingebettete Formulare (leer = oberstes Formular).
    pub forms: Vec<usize>,
    /// Knotenindex im Formular des Elements.
    pub node: usize,
}

/// Was das Fenster nach einem Mausereignis tun soll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PointerResponse {
    /// Neu zeichnen (Einzelbild oder Schieber geändert).
    pub redraw: bool,
    /// Druck auf eine freie Fläche: Das Fenster folgt ab jetzt der Maus (§1).
    pub window_drag_started: bool,
    /// Fenster um (dx, dy) verschieben, damit der Druckpunkt unter der Maus bleibt.
    pub move_window: Option<(i32, i32)>,
    /// Eine Aktion bzw. ein Schieberwert wurde an die Aktions-Schnittstelle gegeben; der
    /// Player sollte seinen Zustand neu übernehmen.
    pub acted: bool,
    /// Ein Menü soll aufgehen (`ui-menus.md`, U3): Rechtsklick in die Playlist, Menüknopf.
    pub menu: Option<MenuRequest>,
    /// Klick auf eine `VisualDisplay` hat die Darstellung umgeschaltet (V4; der Player
    /// speichert sie in der Sitzung und startet ggf. den Takt).
    pub visual_mode: Option<super::wave::VisualMode>,
}

/// Laufender Druck der linken Taste (die Maus ist eingefangen).
#[derive(Debug, Clone, PartialEq, Default)]
enum Press {
    /// kein Druck
    #[default]
    None,
    /// Knopf gedrückt
    Button(HitTarget),
    /// Schieberegler wird gezogen; Wert beim Druck (für Escape)
    Slider(HitTarget, f64),
    /// Fenster wird verschoben; Druckpunkt im Fenster
    Window(i32, i32),
    /// Druck auf einen Playlist-Eintrag (U2): Ziehen zum Umsortieren beim Loslassen
    Playlist {
        t: HitTarget,
        item: usize,
        deferred: bool,
        y0: i32,
    },
    /// Schieber einer Bildlaufleiste wird gezogen (Playlist U2, Ansicht W4); Griffpunkt im
    /// Schieber
    ScrollBar(HitTarget, i32),
    /// Druck auf einen Stern eines `Rating` (W3): beim Loslassen darüber setzen
    Rating(HitTarget),
    /// Druck auf Registerkarte `k` eines `TabControl` mit Datenquelle `src.pin` (X2):
    /// Loslassen über einer anderen Karte verschiebt sie dorthin
    Tab {
        t: HitTarget,
        k: usize,
        src: String,
        pin: String,
    },
    /// Druck auf ein Element ohne Reaktion (nicht verfügbar, andere Klasse)
    Ignored,
}

/// Eingabezustand eines Formulars (nur im obersten Formular benutzt).
#[derive(Debug, Clone, Default)]
pub(super) struct InputState {
    hover: Option<HitTarget>,
    press: Press,
    /// Element unter der Maus für `OnMouseEnter`/`OnMouseLeave` (T6; alle Elemente, auch
    /// nicht verfügbare).
    script_hover: Option<HitTarget>,
    /// Element, das beim Druck getroffen wurde (erhält Move und Up, T6), mit der Taste.
    capture: Option<(HitTarget, MouseButton)>,
    /// Umschalt/Strg (für Klicks in Listen, U2).
    modifiers: Modifiers,
    /// `Rating` mit Vorschau unter der Maus (W3).
    rating_hover: Option<HitTarget>,
    /// `LayoutScrollView` mit Tastaturfokus (W4: nach Klick hinein oder auf seine Leiste).
    scroll_focus: Option<HitTarget>,
}

fn is_slider_class(n: &Node) -> bool {
    n.kind == NodeKind::Control
        && ["Slider", "SliderMasked", "SeekBar"]
            .iter()
            .any(|c| n.class.eq_ignore_ascii_case(c))
}

fn is_button(n: &Node) -> bool {
    n.kind == NodeKind::Control && is_button_class(&n.class)
}

/// Kurzinfo eines Elements unter der Maus (F6c): `Hint` aus dem Skin und die gebundene
/// Aktion (Knöpfe); das Fenster wählt den Text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tooltip {
    /// Eigenschaft `Hint` (nicht leer)
    pub hint: Option<String>,
    /// Name der Aktion des Knopfs (`Source` bzw. `Source.Pin`)
    pub action: Option<String>,
    /// Element (gleiches Element = gleiche Kurzinfo)
    pub target: HitTarget,
}

impl Form {
    /// Kurzinfo des Elements unter (`x`, `y`) (F6c); `None` ohne `Hint` und Aktion.
    pub fn tooltip_at(&self, x: i32, y: i32) -> Option<Tooltip> {
        let t = self.hit_test(x, y)?;
        let f = self.target_form(&t.forms)?;
        let n = f.nodes.get(t.node)?;
        let hint = crate::props::value(&n.properties, "Hint")
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .map(str::to_owned);
        let action = is_button(n).then(|| f.action_name_of(t.node)).flatten();
        (hint.is_some() || action.is_some()).then_some(Tooltip {
            hint,
            action,
            target: t,
        })
    }

    /// Oberstes sichtbares Steuerelement (`control`) unter (`x`, `y`), über alle eingebetteten
    /// Formulare (`ui-behaviour.md` §2.1): Zeichenreihenfolge wie [`Form::render`], das zuletzt
    /// gezeichnete gewinnt; getroffen wird das Rechteck (beschnitten wie beim Zeichnen), bei
    /// `HitTestMode` 2 nur dort, wo das Bild nicht durchsichtig ist, bei 1 nie (BUG-118).
    pub fn hit_test(&self, x: i32, y: i32) -> Option<HitTarget> {
        let mut best = None;
        let clip = self.nodes.first().map(|n| n.rect).unwrap_or_default();
        let clip = Rect::new(clip.x, clip.y, clip.w.max(0), clip.h.max(0));
        let mut path = Vec::new();
        self.hit_backgrounds(0, &clip, x, y, &mut path, &mut best);
        best
    }

    fn hit_backgrounds(
        &self,
        i: usize,
        clip: &Rect,
        x: i32,
        y: i32,
        path: &mut Vec<usize>,
        best: &mut Option<HitTarget>,
    ) {
        let Some(n) = self.nodes.get(i) else {
            return;
        };
        if !n.visible || clip.is_empty() || n.kind != NodeKind::Background {
            return;
        }
        let cc = self.child_clip(i, clip);
        for c in self.by_zorder(&n.controls) {
            self.hit_control(c, &cc, x, y, path, best);
        }
        if let Some(f) = self.docked_form(i) {
            path.push(i);
            f.hit_backgrounds(0, &clip.intersect(&n.rect), x, y, path, best);
            path.pop();
        }
        for c in self.by_zorder(&n.items) {
            self.hit_backgrounds(c, &cc, x, y, path, best);
        }
    }

    fn hit_control(
        &self,
        i: usize,
        clip: &Rect,
        x: i32,
        y: i32,
        path: &mut Vec<usize>,
        best: &mut Option<HitTarget>,
    ) {
        let n = &self.nodes[i];
        if !n.visible || clip.is_empty() {
            return;
        }
        if n.rect.intersect(clip).contains(x, y) && self.takes_mouse_at(i, x, y) {
            *best = Some(HitTarget {
                forms: path.clone(),
                node: i,
            });
        }
        let cc = self.child_clip(i, clip);
        for c in self.by_zorder(&n.controls) {
            self.hit_control(c, &cc, x, y, path, best);
        }
        for c in self.by_zorder(&n.items) {
            self.hit_backgrounds(c, &cc, x, y, path, best);
        }
    }

    /// BUG-118 (`skin-resources.md` Nachtrag 2026-12-31): Nimmt Element `i` die Maus bei
    /// (`x`, `y`) an? `HitTestMode` an der Ressourcen-Referenz bzw. am Verzeichniseintrag
    /// (`Skin`/`Texture`): 1 = nie (durchlassen), 2 = nur wo sein gezeichnetes Bild nicht
    /// durchsichtig ist (Alpha > 0; `HitTestMask` 0 = Alphakanal des Bildes selbst
    /// [UNBESTÄTIGT, andere Masken wie 0]), sonst (0, fehlend) im ganzen Rechteck.
    fn takes_mouse_at(&self, i: usize, x: i32, y: i32) -> bool {
        let Some(tex) = self.texture_of(i) else {
            return true;
        };
        match tex
            .attr("HitTestMode")
            .and_then(|v| v.trim().parse::<i32>().ok())
        {
            Some(1) => false,
            Some(2) => {
                let Some(img) = self.image_named(&tex.image) else {
                    return false;
                };
                // das Bild so gezeichnet, dass (x, y) auf den einzigen Pixel fällt
                let r = self.nodes[i].rect;
                let Some(mut s) = jam_render::Surface::new(1, 1) else {
                    return true;
                };
                let frame = self.image_frame(i, img);
                let dst = Rect::new(r.x - x, r.y - y, r.w, r.h);
                super::draw_skin_image(&mut s, img, frame, dst, &Rect::new(0, 0, 1, 1));
                s.pixel(0, 0).is_some_and(|p| p[3] > 0)
            }
            _ => true,
        }
    }

    /// D0a: Klasse des obersten Steuerelements unter (`x`, `y`) (etwa `PlaylistTabs`).
    pub fn class_at(&self, x: i32, y: i32) -> Option<&str> {
        let t = self.hit_test(x, y)?;
        let f = self.target_form(&t.forms)?;
        f.nodes.get(t.node).map(|n| n.class.as_str())
    }

    /// Formular am Ende des Wegs `forms` (eingebettete Formulare).
    pub fn target_form(&self, forms: &[usize]) -> Option<&Form> {
        let mut f = self;
        for &k in forms {
            f = f.docked_form(k)?;
        }
        Some(f)
    }

    pub(in crate::form) fn target_form_mut(&mut self, forms: &[usize]) -> Option<&mut Form> {
        let mut f = self;
        for &k in forms {
            f = f
                .docked
                .iter_mut()
                .find(|d| d.node == k)
                .map(|d| &mut *d.form)?;
        }
        Some(f)
    }

    /// Knoten eines Treffers.
    pub fn target_node(&self, t: &HitTarget) -> Option<&Node> {
        self.target_form(&t.forms)?.nodes.get(t.node)
    }

    fn set_look(&mut self, t: &HitTarget, look: MouseLook) -> bool {
        let Some(n) = self
            .target_form_mut(&t.forms)
            .and_then(|f| f.nodes.get_mut(t.node))
        else {
            return false;
        };
        if !is_button(n) || n.mouse == look {
            return false;
        }
        n.mouse = look;
        true
    }

    /// Skriptereignis `On<event>` am Element `t` (`skin-script-runtime.md` §2.2, T6);
    /// Mausereignisse mit `X`, `Y` relativ zum Element und ggf. `Button`. Liefert, ob ein
    /// Skript lief (dann ist neu angeordnet).
    fn script_event(
        &mut self,
        t: &HitTarget,
        event: &str,
        at: Option<(i32, i32)>,
        button: Option<MouseButton>,
    ) -> bool {
        let Some(f) = self.target_form_mut(&t.forms) else {
            return false;
        };
        let Some(n) = f.nodes.get(t.node) else {
            return false;
        };
        let Some(name) = n.name.clone() else {
            return false;
        };
        if super::props::value(&n.properties, &format!("On{event}")).is_none() {
            return false;
        }
        let mut args = Vec::new();
        if let Some((x, y)) = at {
            args.push((
                "X".to_owned(),
                crate::script::Value::Int(i64::from(x - n.rect.x)),
            ));
            args.push((
                "Y".to_owned(),
                crate::script::Value::Int(i64::from(y - n.rect.y)),
            ));
        }
        if let Some(b) = button {
            args.push((
                "Button".to_owned(),
                crate::script::Value::str(b.script_name()),
            ));
        }
        match f.run_element_event(&name, event, args) {
            Ok(true) => {
                f.relayout();
                true
            }
            Ok(false) => false,
            Err(e) => {
                f.report_runtime(e);
                false
            }
        }
    }

    /// `OnMouseLeave`/`OnMouseEnter` beim Wechsel des getroffenen Elements, dann
    /// `OnMouseMove` (am eingefangenen Element, sonst am getroffenen).
    fn script_move(&mut self, x: i32, y: i32, hit: Option<HitTarget>) -> bool {
        let mut ran = false;
        if let Some((t, _)) = self.input.capture.clone() {
            return self.script_event(&t, "MouseMove", Some((x, y)), None);
        }
        if hit != self.input.script_hover {
            if let Some(old) = self.input.script_hover.take() {
                ran |= self.script_event(&old, "MouseLeave", None, None);
            }
            if let Some(t) = &hit {
                ran |= self.script_event(t, "MouseEnter", None, None);
            }
            self.input.script_hover = hit.clone();
        }
        if let Some(t) = &hit {
            ran |= self.script_event(t, "MouseMove", Some((x, y)), None);
        }
        ran
    }

    /// Maus über (`x`, `y`) bewegt (§2.2, §2.3, §1).
    pub fn pointer_move(&mut self, x: i32, y: i32) -> PointerResponse {
        let mut r = self.pointer_move_inner(x, y);
        let hit = self.hit_test(x, y);
        r.redraw |= self.script_move(x, y, hit);
        r
    }

    fn pointer_move_inner(&mut self, x: i32, y: i32) -> PointerResponse {
        let mut r = PointerResponse::default();
        match self.input.press.clone() {
            Press::Window(x0, y0) => {
                if (x, y) != (x0, y0) {
                    r.move_window = Some((x - x0, y - y0));
                }
            }
            // eingefangen: Bild 2 bleibt, auch außerhalb (§2.2)
            Press::Button(_) | Press::Ignored | Press::Tab { .. } => {}
            // Ziehen in der Playlist: Einfügelinie und Anzahl (F6a, BUG-031)
            Press::Playlist { t, item, y0, .. } => {
                if let Some(f) = self.target_form_mut(&t.forms) {
                    r.redraw = f.playlist_drag_move(t.node, item, y0, x, y);
                }
            }
            Press::ScrollBar(t, grab) => {
                if let Some(f) = self.target_form_mut(&t.forms) {
                    r.redraw = f.scrollbar_drag(t.node, y, grab);
                }
            }
            Press::Slider(t, _) => {
                r = self.drag_slider(&t, x, y, false);
            }
            Press::None => {
                let hit = self.hit_test(x, y);
                r.redraw = self.update_rating_hover(hit.as_ref(), x, y);
                r.redraw |= self.update_hover(hit);
                r.redraw |= self.update_library_hover(Some((x, y)));
            }
            Press::Rating(t) => {
                let hit = self.hit_test(x, y).filter(|h| *h == t);
                r.redraw = self.update_rating_hover(hit.as_ref(), x, y);
            }
        }
        r
    }

    /// Vorschau eines `Rating` (`skin-layout.md` v0.23 §7.20): Maus über Stern k → k Sterne;
    /// verlässt die Maus das Element, gilt wieder der Wert. Nur bei verfügbarer Bewertung.
    fn update_rating_hover(&mut self, hit: Option<&HitTarget>, x: i32, y: i32) -> bool {
        let new = hit.and_then(|t| {
            let f = self.target_form(&t.forms)?;
            if !f.is_rating(t.node) || !f.rating_state(t.node).0 {
                return None;
            }
            Some((t.clone(), f.rating_star_at(t.node, x, y)?))
        });
        let mut changed = false;
        if let Some(old) = self.input.rating_hover.take() {
            if new.as_ref().is_none_or(|(t, _)| *t != old) {
                if let Some(f) = self.target_form_mut(&old.forms) {
                    changed |= f.nodes[old.node].rating_hover.take().is_some();
                }
            }
        }
        if let Some((t, star)) = new {
            if let Some(f) = self.target_form_mut(&t.forms) {
                changed |= f.nodes[t.node].rating_hover.replace(star) != Some(star);
            }
            self.input.rating_hover = Some(t);
        }
        changed
    }

    /// Maus hat das Fenster verlassen: kein Element mehr unter der Maus (außer bei gehaltener
    /// Taste).
    pub fn pointer_leave(&mut self) -> PointerResponse {
        let mut r = PointerResponse::default();
        if self.input.press == Press::None {
            r.redraw = self.update_hover(None);
            r.redraw |= self.update_rating_hover(None, 0, 0);
            r.redraw |= self.update_library_hover(None);
        }
        if self.input.capture.is_none() {
            if let Some(old) = self.input.script_hover.take() {
                r.redraw |= self.script_event(&old, "MouseLeave", None, None);
            }
        }
        r
    }

    fn update_hover(&mut self, new: Option<HitTarget>) -> bool {
        // Nicht verfügbare Elemente reagieren nicht (§2.2 [UNBESTÄTIGT])
        let new = new.filter(|t| self.target_node(t).is_some_and(|n| n.available));
        if new == self.input.hover {
            return false;
        }
        let mut changed = false;
        if let Some(old) = self.input.hover.take() {
            changed |= self.set_look(&old, MouseLook::Normal);
        }
        if let Some(t) = &new {
            changed |= self.set_look(t, MouseLook::Hover);
        }
        self.input.hover = new;
        changed
    }

    /// Liegt (`x`, `y`) auf einem `TabControl` der Playlists (Datenquelle
    /// `prvPlaylistManager`)? X2: Ablegen von Dateien dort importiert sie als Playlists.
    pub fn playlist_tabs_at(&self, x: i32, y: i32) -> bool {
        let Some(t) = self.hit_test(x, y) else {
            return false;
        };
        let Some(f) = self.target_form(&t.forms) else {
            return false;
        };
        let n = &f.nodes[t.node];
        n.kind == NodeKind::Control
            && n.class.eq_ignore_ascii_case("TabControl")
            && n.bindings
                .iter()
                .any(|b| b.source.trim().eq_ignore_ascii_case("prvPlaylistManager"))
    }

    /// Taste gedrückt bei (`x`, `y`). Links: Knöpfe, Regler, Verschieben; rechts auf einem
    /// Regler: `PositionDefault` (`ui-behaviour.md` v0.2 §2.3); andere Tasten wirken nicht.
    pub fn pointer_down(&mut self, x: i32, y: i32, button: MouseButton) -> PointerResponse {
        self.last_press = Some((x, y));
        // `OnMouseDown` zuerst; das getroffene Element fängt die Maus ein (T6)
        let mut ran = false;
        if self.input.capture.is_none() {
            if let Some(t) = self.hit_test(x, y) {
                ran = self.script_event(&t, "MouseDown", Some((x, y)), Some(button));
                self.input.capture = Some((t, button));
            }
        }
        let mut r = self.pointer_down_inner(x, y, button);
        r.redraw |= ran;
        r
    }

    fn pointer_down_inner(&mut self, x: i32, y: i32, button: MouseButton) -> PointerResponse {
        let mut r = PointerResponse::default();
        if button == MouseButton::Right && self.input.press == Press::None {
            // Rechtsklick in die Playlist wählt (§3.7) und öffnet das Kontextmenü an der
            // Maus (U3); Rechtsklick auf einen Knopf mit Aktion und `PopupMenu` öffnet dessen
            // Menü (Rückfrage 164)
            if let Some(t) = self.hit_test(x, y) {
                let m = self.input.modifiers;
                if let Some(f) = self.target_form_mut(&t.forms) {
                    if f.is_playlist(t.node) && f.nodes[t.node].available {
                        r.redraw = f.playlist_press(t.node, x, y, button, m).changed;
                        r.menu = Some(MenuRequest::PlaylistContext(x, y));
                        return r;
                    }
                    // Playlist-Registerkarte (W5): erst wählen, dann ihr Kontextmenü
                    if let Some((k, src, pin)) = f.tab_at(t.node, x, y) {
                        if src.eq_ignore_ascii_case("prvPlaylistManager") {
                            r.acted = f
                                .actions
                                .as_ref()
                                .is_some_and(|a| a.select_tab(&src, &pin, k));
                            r.redraw = r.acted;
                            r.menu = Some(MenuRequest::TabContext(k, x, y));
                            return r;
                        }
                    }
                    // BUG-122 (M5 Cover → `VisualizationFrame.Visible` → `ContextMenu`):
                    // `<Formular>.Visible` als Kontextmenü schaltet das Fenster um, kein Menü
                    // BUG-134: auch an den Eltern des getroffenen Elements (M5 `ROUNDED`/`CIRCLE`:
                    // die Bindung steht am Panel, getroffen wird ein Kind darüber), außer das
                    // getroffene Element ist ein Knopf mit eigenem Menü
                    let toggle_of = |k: usize| {
                        f.nodes[k].bindings.iter().find_map(|b| {
                            (b.target_pin.eq_ignore_ascii_case("ContextMenu")
                                && (b.source_pin.trim().eq_ignore_ascii_case("Visible")
                                    || b.source_pin.trim().eq_ignore_ascii_case("Visibility")))
                            .then(|| format!("{}.Visible", b.source.trim()))
                        })
                    };
                    let own_menu = is_button(&f.nodes[t.node])
                        && f.nodes[t.node].available
                        && (f.custom_menu_of(t.node).is_some() || f.has_action_binding(t.node));
                    let mut toggle = toggle_of(t.node);
                    let mut up = f.nodes[t.node].parent;
                    while toggle.is_none() && !own_menu {
                        let Some(k) = up else { break };
                        toggle = toggle_of(k);
                        up = f.nodes[k].parent;
                    }
                    if let Some(a) = toggle {
                        f.execute_action(&a);
                        r.acted = true;
                        return r;
                    }
                    let n = &f.nodes[t.node];
                    // Antwort 548: Knopf an `<CustomContextMenu>.ContextMenu` – dessen Menü
                    // ist das Kontextmenü des Knopfs (auch mit eigener `Action`)
                    let custom = f.custom_menu_of(t.node);
                    if is_button(n)
                        && n.available
                        && (custom.is_some() || f.has_action_binding(t.node))
                    {
                        if let Some(req) = f.button_menu(t.node) {
                            r.menu = Some(req);
                            if let Some(name) = custom {
                                self.note_custom_menu(&t.forms, name);
                            }
                            return r;
                        }
                    }
                }
            }
            return self.slider_to_default(x, y);
        }
        if button != MouseButton::Left {
            return r;
        }
        // Liegengebliebener Druck (Loslassen nicht gemeldet, z. B. nach dem Ziehen durch die
        // Fensterverwaltung): verwerfen
        match std::mem::take(&mut self.input.press) {
            Press::Button(t) => {
                r.redraw |= self.set_look(&t, MouseLook::Normal);
            }
            Press::Slider(t, _) => {
                if let Some(f) = self.target_form_mut(&t.forms) {
                    f.nodes[t.node].drag_value = None;
                }
                r.redraw = true;
            }
            _ => {}
        }
        // Schnellsuche (V4): Druck ins Suchfeld setzt den Eingabefokus, Druck anderswohin
        // nimmt ihn (außer auf den Knopf zum Leeren)
        let hit = self.hit_test(x, y);
        // BUG-119: Fokus auf die Liste des getroffenen Felds
        let (on_search, on_cancel) = hit
            .as_ref()
            .and_then(|t| {
                let f = self.target_form(&t.forms)?;
                Some((
                    (f.is_search_edit(t.node) && f.nodes[t.node].available)
                        .then(|| f.search_target_of(t.node)),
                    f.has_search_cancel_action(t.node),
                ))
            })
            .unwrap_or((None, false));
        if !on_cancel {
            r.redraw |= self.focus_search_field(on_search);
        }
        // Tastaturfokus eines `LayoutScrollView` (W4): Klick hinein oder auf seine Leiste
        self.input.scroll_focus = self.scroll_view_target(hit.as_ref(), x, y);
        let Some(t) = hit else {
            // freie Fläche (nur Layout-Objekte): Fenster verschieben (§1)
            self.input.press = Press::Window(x, y);
            r.window_drag_started = true;
            return r;
        };
        // BUG-127: Verweis in einer Textanzeige mit BB-Codes (`HitTestByText`)
        if let Some(f) = self.target_form_mut(&t.forms) {
            if let Some(link) = f.hyperlink_at(t.node, x, y) {
                r.acted = f.hyperlink_click(t.node, &link);
                r.redraw = true;
                self.input.press = Press::Ignored;
                return r;
            }
        }
        let Some(n) = self.target_node(&t) else {
            return r;
        };
        // Ein nicht verfügbares Element sperrt das Verschieben, reagiert aber nicht
        // [UNBESTÄTIGT, §1]
        let rating = self
            .target_form(&t.forms)
            .is_some_and(|f| f.is_rating(t.node) && f.rating_state(t.node).0);
        if !n.available {
            // F6b: Druck auf einen gesperrten Knopf melden (sonst „keine Reaktion“)
            if is_button(n) {
                if let Some(f) = self.target_form(&t.forms) {
                    if let (Some(a), Some(name)) = (&f.actions, f.action_name_of(t.node)) {
                        a.unavailable_pressed(&name);
                    }
                }
            }
            self.input.press = Press::Ignored;
        } else if rating {
            // Bewertung (W3): gesetzt wird beim Loslassen über dem Element
            self.input.press = Press::Rating(t);
        } else if is_button(n) {
            self.update_hover(Some(t.clone()));
            r.redraw = self.set_look(&t, MouseLook::Pressed);
            self.input.press = Press::Button(t);
        } else if n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case("VisualDisplay") {
            // eingebaute Visualisierung umschalten (V4, JamPlayer-Festlegung)
            r.visual_mode = Some(self.cycle_visual_mode());
            r.redraw = true;
            self.input.press = Press::Ignored;
        } else if is_slider_class(n) {
            let old = self
                .target_form(&t.forms)
                .map_or(0.0, |f| f.slider_position(t.node));
            self.input.press = Press::Slider(t.clone(), old);
            r = self.drag_slider(&t, x, y, false);
        } else {
            // Playlist: Auswahl, Zuklappen, Ziehen (T4, U2); Bildlaufleiste der Playlist
            let m = self.input.modifiers;
            let mut press = Press::Ignored;
            if let Some(f) = self.target_form_mut(&t.forms) {
                // Registerkarte (W5): Datenquelle umschalten; Ziehen verschiebt sie (X2)
                if let Some((k, src, pin)) = f.tab_at(t.node, x, y) {
                    r.acted = f
                        .actions
                        .as_ref()
                        .is_some_and(|a| a.select_tab(&src, &pin, k));
                    r.redraw = r.acted;
                    self.input.press = Press::Tab {
                        t: t.clone(),
                        k,
                        src,
                        pin,
                    };
                    return r;
                }
                if f.is_playlist(t.node) && f.click_playlist_mark(t.node, x, y) {
                    // Bewertungsbild (W3): Bewertung setzen, sonst nichts
                    r.acted = true;
                    r.redraw = true;
                } else if f.is_playlist(t.node) {
                    let p = f.playlist_press(t.node, x, y, button, m);
                    r.redraw = p.changed;
                    if let Some(item) = p.item {
                        press = Press::Playlist {
                            t: t.clone(),
                            item,
                            deferred: p.deferred,
                            y0: y,
                        };
                    }
                } else if let Some((changed, grab)) = f.scrollbar_press(t.node, y) {
                    r.redraw = changed;
                    if let Some(grab) = grab {
                        press = Press::ScrollBar(t.clone(), grab);
                    }
                }
            }
            self.input.press = press;
        }
        r
    }

    /// Umschalt-/Strg-Zustand (vom Fenster bei jeder Änderung gemeldet, U2).
    pub fn set_modifiers(&mut self, m: Modifiers) {
        self.input.modifiers = m;
    }

    /// Taste: geht an den `LayoutScrollView` mit Fokus (W4), sonst an die erste sichtbare
    /// Playlist (§3.7, U2).
    pub fn key_down(&mut self, key: ListKey) -> PointerResponse {
        let mut r = PointerResponse::default();
        if let Some(t) = self.input.scroll_focus.clone() {
            if let Some(f) = self.target_form_mut(&t.forms) {
                if f.nodes.get(t.node).is_some_and(|n| n.visible) && f.is_scroll_view(t.node) {
                    r.redraw = f.scroll_view_key(t.node, key);
                    return r;
                }
            }
            self.input.scroll_focus = None;
        }
        let m = self.input.modifiers;
        let Some((forms, node)) = self.key_playlist() else {
            return r;
        };
        if let Some(f) = self.target_form_mut(&forms) {
            let (redraw, acted) = f.playlist_key(node, key, m);
            r.redraw = redraw;
            r.acted = acted;
        }
        r
    }

    /// Doppelklick bei (`x`, `y`) (nach dem zweiten Druck gemeldet): Eintrag einer Playlist
    /// abspielen (T4); sonst nichts.
    pub fn pointer_double_click(&mut self, x: i32, y: i32) -> PointerResponse {
        let mut r = PointerResponse::default();
        let Some(t) = self.hit_test(x, y) else {
            return r;
        };
        if let Some(f) = self.target_form_mut(&t.forms) {
            if f.is_playlist(t.node) && f.nodes[t.node].available {
                r.acted = f.playlist_double_click(t.node, x, y);
                r.redraw = r.acted;
            }
        }
        r
    }

    /// Taste losgelassen bei (`x`, `y`): Aktion eines Knopfs nur über dem Element (§2.2
    /// [UNBESTÄTIGT]), Schieberwert übernehmen (§2.3).
    pub fn pointer_up(&mut self, x: i32, y: i32, button: MouseButton) -> PointerResponse {
        // erst `OnClick` und die Aktion (wie VCL), dann `OnMouseUp` am eingefangenen Element
        // [UNBESTÄTIGT, Rückfrage 136]
        let mut r = self.pointer_up_inner(x, y, button);
        if let Some((t, b)) = self.input.capture.clone() {
            if b == button {
                self.input.capture = None;
                r.redraw |= self.script_event(&t, "MouseUp", Some((x, y)), Some(button));
            }
        }
        r
    }

    fn pointer_up_inner(&mut self, x: i32, y: i32, button: MouseButton) -> PointerResponse {
        let mut r = PointerResponse::default();
        if button != MouseButton::Left {
            return r;
        }
        match std::mem::take(&mut self.input.press) {
            Press::Button(t) => {
                let over = self.hit_test(x, y).as_ref() == Some(&t);
                if over {
                    self.set_look(&t, MouseLook::Hover);
                    let mut cancel = None;
                    let mut custom = None;
                    if let Some(f) = self.target_form_mut(&t.forms) {
                        cancel = f
                            .search_cancel_target(t.node)
                            .filter(|_| f.nodes[t.node].available);
                        // Knopf mit `PopupMenu` ohne Aktion: Menü unter dem Knopf (U3)
                        // F6a: an `<Provider>.ContextMenu` gebunden (Lesezeichen) ebenso
                        // Antwort 548: das Menü eines `CustomContextMenu` öffnet der
                        // Linksklick nur, wenn der Knopf keine eigene `Action` hat
                        let own = f.custom_menu_of(t.node);
                        let action = f.has_action_binding(t.node);
                        let ctx = f.context_menu_of(t.node).is_some() && !(own.is_some() && action);
                        match f.button_menu(t.node) {
                            Some(req) if ctx || !action => {
                                r.menu = Some(req);
                                custom = own;
                                if let Some(name) = f.nodes[t.node].name.clone() {
                                    if let Err(e) = f.run_element_event(&name, "Click", Vec::new())
                                    {
                                        f.report_runtime(e);
                                    }
                                }
                            }
                            _ => {
                                // F6a: unbekanntes Menü melden statt still nichts zu tun
                                let mut reported = false;
                                if !f.has_action_binding(t.node) {
                                    if let Some(v) = f.unknown_popup_menu(t.node) {
                                        if let Some(a) = &f.actions {
                                            a.unknown_menu(&v);
                                            reported = true;
                                        }
                                    }
                                }
                                r.acted = f.press_action(t.node);
                                // F6b (Bedienprobe 414): Knopf ohne Aktion, Menü und Skript
                                // melden
                                if !r.acted && !reported && is_button(&f.nodes[t.node]) {
                                    if let Some(a) = &f.actions {
                                        let name = f.nodes[t.node].name.clone().unwrap_or_default();
                                        a.no_effect(&name);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(st) = cancel {
                        // `<SearchEdit>.Cancel`: Feld leeren (V4), nur das eigene (BUG-119)
                        self.set_search_text_for(st, "", 0);
                    }
                    if let Some(name) = custom {
                        self.note_custom_menu(&t.forms, name);
                    }
                } else {
                    self.set_look(&t, MouseLook::Normal);
                    self.input.hover = None;
                }
                r.redraw = true;
                self.update_hover(self.hit_test(x, y));
            }
            Press::Slider(t, _) => {
                r = self.drag_slider(&t, x, y, true);
                r.redraw |= self.update_hover(self.hit_test(x, y));
            }
            Press::Playlist {
                t,
                item,
                deferred,
                y0,
            } => {
                // F6a (BUG-032): auf eine Registerkarte gezogen → in diese Playlist verschieben
                // (mit Strg kopieren)
                let dragged = (y - y0).abs() >= super::lists::DRAG_THRESHOLD
                    || self
                        .target_form(&t.forms)
                        .is_some_and(|f| f.pl_drag.is_some());
                let tab = self
                    .hit_test(x, y)
                    .filter(|_| dragged)
                    .and_then(|h| self.target_form(&h.forms)?.tab_at(h.node, x, y));
                let copy = self.input.modifiers.ctrl;
                if let Some(f) = self.target_form_mut(&t.forms) {
                    if let Some((k, src, pin)) = tab {
                        let items = f.playlist_drag_items(t.node, item);
                        f.playlist_drag_end();
                        r.acted = f
                            .actions
                            .as_ref()
                            .is_some_and(|a| a.drop_on_tab(&src, &pin, k, &items, copy));
                        r.redraw = true;
                    } else {
                        let (redraw, acted) = f.playlist_release(t.node, item, deferred, y0, x, y);
                        r.redraw = redraw;
                        r.acted = acted;
                    }
                }
                r.redraw |= self.update_hover(self.hit_test(x, y));
            }
            Press::ScrollBar(t, grab) => {
                if let Some(f) = self.target_form_mut(&t.forms) {
                    r.redraw = f.scrollbar_drag(t.node, y, grab);
                }
            }
            Press::Rating(t) => {
                if self.hit_test(x, y).as_ref() == Some(&t) {
                    if let Some(f) = self.target_form_mut(&t.forms) {
                        r.acted = f.click_rating(t.node, x, y);
                    }
                }
                r.redraw = true;
                let hit = self.hit_test(x, y);
                self.update_rating_hover(hit.as_ref(), x, y);
                self.update_hover(hit);
            }
            Press::Tab { t, k, src, pin } => {
                // Loslassen über einer anderen Karte desselben `TabControl` (X2)
                if let Some(f) = self.target_form_mut(&t.forms) {
                    if let Some((to, s2, p2)) = f.tab_at(t.node, x, y) {
                        if to != k && s2 == src && p2 == pin {
                            r.acted = f
                                .actions
                                .as_ref()
                                .is_some_and(|a| a.move_tab(&src, &pin, k, to));
                            r.redraw = r.acted;
                        }
                    }
                }
                r.redraw |= self.update_hover(self.hit_test(x, y));
            }
            Press::Window(..) | Press::Ignored | Press::None => {
                r.redraw = self.update_hover(self.hit_test(x, y));
            }
        }
        r
    }

    /// Escape (`ui-behaviour.md` v0.2 §2.3): Ziehen abbrechen. Ein Regler kehrt zum Wert beim
    /// Druck zurück (wurde er laufend übernommen, wird der alte Wert erneut übergeben
    /// [UNBESTÄTIGT]); ein gedrückter Knopf wird ohne Aktion losgelassen; das Verschieben des
    /// Fensters endet.
    pub fn pointer_cancel(&mut self) -> PointerResponse {
        let mut r = PointerResponse::default();
        match std::mem::take(&mut self.input.press) {
            Press::Slider(t, old) => {
                let Some(f) = self.target_form_mut(&t.forms) else {
                    return r;
                };
                f.nodes[t.node].drag_value = None;
                r.redraw = true;
                if let Some((source, pin)) = f.slider_binding(t.node) {
                    if f.pin_source.slider_immediate(&source, &pin) {
                        r.acted = f.send_slider(&source, &pin, old);
                    }
                }
            }
            Press::Button(t) => {
                r.redraw = self.set_look(&t, MouseLook::Normal);
                self.input.hover = None;
            }
            _ => {}
        }
        r
    }

    /// Rechtsklick auf einen verfügbaren Regler: `PositionDefault`, falls festgelegt.
    fn slider_to_default(&mut self, x: i32, y: i32) -> PointerResponse {
        let mut r = PointerResponse::default();
        let Some(t) = self.hit_test(x, y) else {
            return r;
        };
        let Some(f) = self.target_form_mut(&t.forms) else {
            return r;
        };
        let n = &f.nodes[t.node];
        if !n.available || !is_slider_class(n) {
            return r;
        }
        let Some((source, pin)) = f.slider_binding(t.node) else {
            return r;
        };
        if let Some(v) = f.pin_source.slider_default(&source, &pin) {
            r.acted = f.send_slider(&source, &pin, v);
            r.redraw = true;
        }
        r
    }

    /// Mausrad über (`x`, `y`), `notches` Rasten (positiv = hoch): Schieberegler um je
    /// `PositionSmallChange` (§2.3).
    pub fn wheel(&mut self, x: i32, y: i32, notches: f64) -> PointerResponse {
        let mut r = PointerResponse::default();
        let hit = self.hit_test(x, y);
        let view = self.scroll_view_target(hit.as_ref(), x, y);
        let Some(t) = hit else {
            // freie Fläche einer Ansicht (W4)
            if let Some(v) = view {
                if let Some(f) = self.target_form_mut(&v.forms) {
                    r.redraw = f.scroll_view_wheel(v.node, notches);
                }
            }
            return r;
        };
        let Some(f) = self.target_form_mut(&t.forms) else {
            return r;
        };
        let n = &f.nodes[t.node];
        if f.is_playlist(t.node) {
            // Playlist: eine Zeile je Raste (§3.7)
            r.redraw = f.playlist_scroll(t.node, notches);
            return r;
        }
        if let Some(list) = f.scrollbar_list(t.node) {
            // über ihrer Bildlaufleiste ebenso [UNBESTÄTIGT]
            r.redraw = f.playlist_scroll(list, notches);
            return r;
        }
        if !n.available || !is_slider_class(n) {
            // `LayoutScrollView` und seine Leiste: drei Zeilen je Raste (W4)
            if let Some(v) = f.scroll_view_of(t.node) {
                r.redraw = f.scroll_view_wheel(v, notches);
            }
            return r;
        }
        let Some((source, pin)) = f.slider_binding(t.node) else {
            return r;
        };
        let step = f.pin_source.slider_step(&source, &pin);
        let v = (f.slider_position(t.node) + notches * step).clamp(0.0, 1.0);
        r.acted = f.send_slider(&source, &pin, v);
        r.redraw = true;
        r
    }

    /// `LayoutScrollView` zum Treffer `hit` (Element darin oder seine Leiste), ohne Treffer die
    /// Ansicht unter (`x`, `y`) im obersten oder einem eingebetteten Formular (W4).
    fn scroll_view_target(&self, hit: Option<&HitTarget>, x: i32, y: i32) -> Option<HitTarget> {
        if let Some(t) = hit {
            let f = self.target_form(&t.forms)?;
            return f.scroll_view_of(t.node).map(|v| HitTarget {
                forms: t.forms.clone(),
                node: v,
            });
        }
        fn find(f: &Form, x: i32, y: i32, path: &mut Vec<usize>) -> Option<HitTarget> {
            for d in &f.docked {
                if !f.nodes[d.node].visible || !f.nodes[d.node].rect.contains(x, y) {
                    continue;
                }
                path.push(d.node);
                if let Some(t) = find(&d.form, x, y, path) {
                    return Some(t);
                }
                path.pop();
            }
            f.scroll_view_at(x, y).map(|v| HitTarget {
                forms: path.clone(),
                node: v,
            })
        }
        find(self, x, y, &mut Vec::new())
    }

    /// Hat ein `LayoutScrollView` den Tastaturfokus (W4)?
    pub fn has_scroll_focus(&self) -> bool {
        self.input.scroll_focus.is_some()
    }

    /// Tastaturfokus des `LayoutScrollView` aufgeben (Fenster verliert den Fokus).
    pub fn clear_scroll_focus(&mut self) {
        self.input.scroll_focus = None;
    }

    /// Bindung `Action` → (Quelle, Pin) eines Schiebereglers.
    fn slider_binding(&self, i: usize) -> Option<(String, String)> {
        self.nodes[i]
            .bindings
            .iter()
            .find(|b| b.target_pin.eq_ignore_ascii_case("Action") && !b.source.trim().is_empty())
            .map(|b| (b.source.trim().to_owned(), b.source_pin.trim().to_owned()))
    }

    /// Klick auf Stern k eines `Rating` (`skin-layout.md` v0.23 §7.20): setzt k; Klick auf den
    /// Stern des aktuellen Werts setzt 0. Liefert, ob die Bewertung übergeben wurde.
    pub fn click_rating(&mut self, i: usize, x: i32, y: i32) -> bool {
        let Some(star) = self.rating_star_at(i, x, y) else {
            return false;
        };
        let (available, value) = self.rating_state(i);
        let Some((source, _)) = self.rating_binding(i).filter(|_| available) else {
            return false;
        };
        let new = if star == value { 0 } else { star };
        let done = self
            .actions
            .as_ref()
            .is_some_and(|a| a.set_rating(&source, new));
        self.scripts_log(format!(
            "Bewertung „{source}“ = {new}{}",
            if done { "" } else { " (nicht übernommen)" }
        ));
        done
    }

    /// Klick auf ein Bewertungsbild eines Playlist-Eintrags (W3): wie [`Form::click_rating`].
    /// `false`, wenn (`x`, `y`) kein Bewertungsbild trifft oder niemand die Bewertung annimmt.
    pub fn click_playlist_mark(&mut self, i: usize, x: i32, y: i32) -> bool {
        let Some((k, star)) = self.playlist_mark_at(i, x, y) else {
            return false;
        };
        let value = self
            .pin_source
            .playlist()
            .and_then(|d| d.entries.get(k))
            .map_or(0, |t| t.rating.unwrap_or(0));
        let new = if star == value { 0 } else { star };
        self.actions
            .as_ref()
            .is_some_and(|a| a.rate_entries(&[k], new))
    }

    fn send_slider(&mut self, source: &str, pin: &str, v: f64) -> bool {
        let done = self
            .actions
            .as_ref()
            .is_some_and(|a| a.set_slider(source, pin, v));
        self.scripts_log(format!(
            "Schieberegler „{source}.{pin}“ = {v:.4}{}",
            if done { "" } else { " (nicht übernommen)" }
        ));
        true
    }

    /// Position p (0…1) für die Maus bei (`x`, `y`) (§2.3): Schiebermitte unter der Maus,
    /// p = (x − X − tw/2) / (W − tw); senkrecht von unten [UNBESTÄTIGT]. `SliderMasked`: aus der
    /// Wertekarte ([`Form::slider_masked_value_at`], v0.3); `None` = Stelle ohne Wert (Alpha 0
    /// oder außerhalb), der Wert bleibt. Ohne Karte (ein Einzelbild) entlang der längeren Seite
    /// [UNBESTÄTIGT].
    pub fn slider_value_at(&self, i: usize, x: i32, y: i32) -> Option<f64> {
        let n = &self.nodes[i];
        if n.class.eq_ignore_ascii_case("SliderMasked") && self.slider_has_map(i) {
            return self.slider_masked_value_at(i, x, y);
        }
        let r = n.rect;
        let frac = |pos: i32, start: i32, len: i32, thumb: i32| {
            let span = f64::from(len - thumb);
            if span <= 0.0 {
                return 0.0;
            }
            ((f64::from(pos - start) - f64::from(thumb) / 2.0) / span).clamp(0.0, 1.0)
        };
        if n.class.eq_ignore_ascii_case("SliderMasked") {
            return Some(if r.w >= r.h {
                frac(x, r.x, r.w, 0)
            } else {
                1.0 - frac(y, r.y, r.h, 0)
            });
        }
        let (tw, th) = self.slider_thumb_size(i).unwrap_or((0, 0));
        Some(if self.slider_vertical(i) {
            1.0 - frac(y, r.y, r.h, th)
        } else {
            frac(x, r.x, r.w, tw)
        })
    }

    /// `SliderMasked` mit Wertekarte (mindestens zwei Einzelbilder).
    fn slider_has_map(&self, i: usize) -> bool {
        self.texture_of(i)
            .and_then(|t| self.image_named(&t.image))
            .is_some_and(|img| img.frame_count() >= 2)
    }

    /// Schieberegler ziehen: Wert anzeigen; laufend übernehmen, wenn `PositionImmediateChanging`
    /// gilt, sonst erst bei `release` (§2.3).
    fn drag_slider(&mut self, t: &HitTarget, x: i32, y: i32, release: bool) -> PointerResponse {
        let mut r = PointerResponse::default();
        let Some(f) = self.target_form_mut(&t.forms) else {
            return r;
        };
        let old = f.nodes[t.node].drag_value;
        // Stelle ohne Wert (SliderMasked: Alpha 0, außerhalb der Karte): letzter Wert bleibt
        let Some(v) = f.slider_value_at(t.node, x, y).or(old) else {
            if release {
                f.nodes[t.node].drag_value = None;
            }
            return r;
        };
        let binding = f.slider_binding(t.node);
        f.nodes[t.node].drag_value = (!release).then_some(v);
        r.redraw = old != Some(v) || release;
        if let Some((source, pin)) = binding {
            let immediate = f.pin_source.slider_immediate(&source, &pin);
            if release || (immediate && old != Some(v)) {
                r.acted = f.send_slider(&source, &pin, v);
            }
        }
        r
    }

    /// Aktion eines Knopfs: `OnClick`-Skript und die über `Action` gebundene Aktion (wie
    /// [`Form::click`]). Bei einem anderen `SourcePin` als `Action` heißt die Aktion
    /// `Quelle.Pin`. Liefert, ob etwas ausgeführt wurde.
    /// Name der Aktion von Element `k` (`Source` bzw. `Source.Pin` der letzten Bindung an
    /// `Action`).
    pub(super) fn action_name_of(&self, k: usize) -> Option<String> {
        self.nodes[k]
            .bindings
            .iter()
            .rev()
            .find(|b| b.target_pin.eq_ignore_ascii_case("Action") && !b.source.trim().is_empty())
            .map(|b| {
                let (s, p) = (b.source.trim(), b.source_pin.trim());
                if p.is_empty() || p.eq_ignore_ascii_case("Action") {
                    s.to_owned()
                } else {
                    format!("{s}.{p}")
                }
            })
    }

    fn press_action(&mut self, k: usize) -> bool {
        let mut ran = false;
        if let Some(name) = self.nodes[k].name.clone() {
            match self.run_element_event(&name, "Click", Vec::new()) {
                Ok(v) => ran = v,
                Err(e) => self.report_runtime(e),
            }
        }
        // H5c: Aktion auf einen Pin eines Elements bzw. Formulars (Antwort 451 Nr. 1)
        let pin_binding = self.nodes[k]
            .bindings
            .iter()
            .rev()
            .find(|b| b.target_pin.eq_ignore_ascii_case("Action") && !b.source.trim().is_empty())
            .cloned();
        if let Some(done) = pin_binding.and_then(|b| self.element_pin_action(&b)) {
            let _ = done;
            self.relayout();
            return true;
        }
        let action = self.action_name_of(k);
        let mut acted = false;
        if let Some(a) = action {
            // `<SearchEdit>.Cancel` leert das Feld im Formular (V4), sonst an den Player
            let cancel = a
                .split_once('.')
                .is_some_and(|(s, p)| self.is_search_cancel(s, p));
            if !cancel {
                self.execute_action(&a);
            }
            acted = true;
        }
        if ran || acted {
            self.relayout();
        }
        ran || acted
    }
}
