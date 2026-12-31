//! Aussehen der Menüs aus der Skin-Gruppe `menu` (`ui-menus.md` v0.1 §1) und Menüknöpfe
//! (`PopupMenu`, `skin-object-model-katalog.md`).

use jam_render::Rect;
use jam_skin_format::xml::Element;

use super::Form;
use crate::menu::MenuLook;
use crate::props;
use crate::resources::{ColorRef, TextureRef};
use crate::text::{HAlign, VAlign};

/// Bildeigenschaften der Gruppe `menu`.
const TEXTURES: [&str; 4] = ["Texture", "TextureGutter", "TextureSeparator", "Glyphs"];

/// `property`-Liste der Gruppe `menu` im Schema (Name ohne Groß-/Kleinschreibung, §2 von
/// `skin-object-model.md`); `None`, wenn es die Gruppe nicht gibt.
pub(super) fn menu_group(schema: &Element) -> Option<Vec<Element>> {
    let groups: Vec<&Element> = schema
        .children_named("properties")
        .flat_map(|p| p.children.iter())
        .filter(|g| g.name.eq_ignore_ascii_case("menu"))
        .collect();
    if groups.is_empty() {
        return None;
    }
    Some(
        groups
            .iter()
            .flat_map(|g| {
                g.children_named("property").chain(
                    g.children_named("properties")
                        .flat_map(|p| p.children_named("property")),
                )
            })
            .cloned()
            .collect(),
    )
}

/// Menü eines Knopfs (`PopupMenu`); JamPlayer bietet nur diese an (Rückfrage 164).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupMenu {
    /// `pmMainMenu`: Hauptmenü
    Main,
    /// `pmPlaylistList`: Liste der Playlists
    PlaylistList,
    /// `pmAdd`: Hinzufügen
    Add,
    /// `pmSorting`: Sortieren
    Sorting,
    /// `pmEqualizer`: Equalizer (U5: Voreinstellungen)
    Equalizer,
    /// `pmEQPresets`: Equalizer-Voreinstellungen (U5)
    EqPresets,
    /// `pmDelete`: Entfernen (F6a, BUG-027)
    Delete,
    /// `pmMisc`: Verschiedenes (`ui-menus.md` §5, F6c); öffnet oberhalb des Knopfs
    Misc,
    /// `pmManagePlaylist`: Playlist verwalten (F6a)
    ManagePlaylist,
    /// `pmQuickOptions`: Schnelleinstellungen (F6a)
    QuickOptions,
    /// `pmUtilities`: Werkzeuge (F6a)
    Utilities,
    /// `pmMLGroupingPresets`: Gruppierungsvorlagen der Bibliothek (F6a)
    GroupingPresets,
    /// Lesezeichen: Knopf an `prvBookmarks.ContextMenu` (F6a, BUG-033)
    Bookmarks,
    /// H5c (Antwort 451 Nr. 4): Menüs aus ACS4-Skins, deren Inhalt noch nicht beobachtet ist;
    /// der Player füllt sie mit eigenen Einträgen [UNBESTÄTIGT, Rückfragen 459–468]. Wert:
    /// Name im Skin (siehe [`EXTRA_MENUS`]).
    Extra(&'static str),
}

/// Menünamen für [`PopupMenu::Extra`] (Antwort 451 Nr. 4).
pub const EXTRA_MENUS: &[&str] = &[
    "pmPlaylistMain",
    "pmDisplay",
    "pmJump",
    "pmMLTable",
    "pmMLGroupingTree",
    "pmMLMainMenu",
    "pmMLMisc",
    "pmMLDelete",
    "pmMLTableViews",
    "LyricsBoxFontScalingContextMenu",
    // R2 (BUG-056, M5): Inhalte noch nicht beobachtet [UNBESTÄTIGT, Rückfrage 489]
    "pmNewPlaylist",
    "pmPlaylistTabs",
    "pmTray",
    "CopyToClipboardContextMenu",
    // Menü eines Providers der Klasse `CustomContextMenu` des Skins (`<Name>.ContextMenu`)
    CUSTOM_CONTEXT_MENU,
];

/// Name für [`PopupMenu::Extra`] bei einem Knopf an `<CustomContextMenu>.ContextMenu` (R2);
/// Antwort 548: die Einträge (`items` des Providers) liefert
/// [`Form::custom_menu_entries`], gewählt wird mit [`Form::custom_menu_choose`].
pub const CUSTOM_CONTEXT_MENU: &str = "CustomContextMenu";

impl PopupMenu {
    /// Wert von `PopupMenu` (ohne Groß-/Kleinschreibung); andere Werte: `None`.
    pub fn parse(s: &str) -> Option<PopupMenu> {
        let s = s.trim();
        [
            ("pmMainMenu", PopupMenu::Main),
            ("pmPlaylistList", PopupMenu::PlaylistList),
            ("pmAdd", PopupMenu::Add),
            ("pmSorting", PopupMenu::Sorting),
            ("pmEqualizer", PopupMenu::Equalizer),
            ("pmEQPresets", PopupMenu::EqPresets),
            ("pmDelete", PopupMenu::Delete),
            ("pmMisc", PopupMenu::Misc),
            ("pmManagePlaylist", PopupMenu::ManagePlaylist),
            ("pmQuickOptions", PopupMenu::QuickOptions),
            ("pmUtilities", PopupMenu::Utilities),
            ("pmMLGroupingPresets", PopupMenu::GroupingPresets),
        ]
        .into_iter()
        .find(|(n, _)| s.eq_ignore_ascii_case(n))
        .map(|(_, m)| m)
        .or_else(|| {
            EXTRA_MENUS
                .iter()
                .find(|n| s.eq_ignore_ascii_case(n))
                .map(|n| PopupMenu::Extra(n))
        })
    }

    /// Menü eines Providers mit dem Pin `ContextMenu` (Katalog: `prvBookmarks`); andere:
    /// `None`.
    pub fn of_provider(source: &str) -> Option<PopupMenu> {
        source
            .trim()
            .eq_ignore_ascii_case("prvBookmarks")
            .then_some(PopupMenu::Bookmarks)
    }
}

/// Wunsch des Formulars, ein Menü zu öffnen (Koordinaten relativ zum Fenster).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuRequest {
    /// Kontextmenü der Playlist an der Mausposition (§3).
    PlaylistContext(i32, i32),
    /// Menü eines Knopfs mit linker oberer Ecke bei (x, y) = (Knopf-x, Knopf-y + Höhe).
    Button(PopupMenu, i32, i32),
    /// Kontextmenü der Playlist-Registerkarte `k` an der Mausposition (W5).
    TabContext(usize, i32, i32),
}

impl Form {
    /// Bilder der Gruppe `menu` (zum Vorladen).
    pub(super) fn menu_textures(&self) -> Vec<String> {
        let Some(list) = &self.menu_props else {
            return Vec::new();
        };
        TEXTURES
            .iter()
            .filter_map(|n| props::find(list, n))
            .map(TextureRef::parse)
            .filter(TextureRef::is_set)
            .filter_map(|t| self.resources.resolve_texture(&t))
            .map(|t| t.image)
            .collect()
    }

    /// Bedienzustand der Playlist, die Tasten erhält (Auswahl, Fokus; für Menübefehle, U3).
    pub fn key_playlist_ui(&self) -> Option<super::PlaylistUi> {
        let (forms, k) = self.key_playlist()?;
        Some(self.target_form(&forms)?.playlist_ui(k))
    }

    /// W-6: alle Gruppen der Playlist, die Tasten erhält, zu- bzw. aufklappen. Liefert, ob neu
    /// zu zeichnen ist.
    pub fn key_playlist_collapse_all(&mut self, collapse: bool) -> bool {
        let Some((forms, k)) = self.key_playlist() else {
            return false;
        };
        self.target_form_mut(&forms)
            .is_some_and(|f| f.playlist_collapse_all(k, collapse))
    }

    /// Einträge `items` (Indizes) der Playlist, die Tasten erhält, auswählen und den ersten
    /// fokussieren und zeigen (H4). Liefert, ob neu zu zeichnen ist.
    pub fn key_playlist_select(&mut self, items: &[usize]) -> bool {
        let Some((forms, k)) = self.key_playlist() else {
            return false;
        };
        self.target_form_mut(&forms)
            .is_some_and(|f| f.playlist_select_items(k, items))
    }

    /// Farbe `FontDisabled` der Gruppe `menu` (Schema), falls der Skin sie setzt (X3,
    /// `skin-list-controls.md` §3.9).
    pub fn scheme_disabled_color(&self) -> Option<u32> {
        let list = self.menu_props.as_ref()?;
        let p = props::find(list, "FontDisabled")?;
        self.resources.resolve_list_font(p).color
    }

    /// Hat der Skin eine Gruppe `menu`?
    pub fn has_menu_group(&self) -> bool {
        self.menu_props.is_some()
    }

    /// Aussehen der Menüs (§1): Werte der Gruppe `menu`; fehlt sie oder ein Wert, gilt die
    /// Vorgabe [`MenuLook::fallback`] (Rückfrage 161). `FontSelected` fehlt: `Font`.
    pub fn menu_look(&self) -> MenuLook {
        let mut look = MenuLook::fallback(self.fonts.clone());
        let Some(list) = &self.menu_props else {
            return look;
        };
        let font = |name: &str| {
            let p = props::find(list, name)?;
            let spec = self.resources.resolve_list_font(p);
            (spec.name.is_some() || spec.height.is_some() || spec.color.is_some())
                .then(|| self.make_style(&spec, HAlign::Left, VAlign::Center))
        };
        if let Some(f) = font("Font") {
            look.font_selected = f.clone();
            look.font = f;
        }
        if let Some(f) = font("FontDisabled") {
            look.font_disabled = f;
        }
        if let Some(f) = font("FontSelected") {
            look.font_selected = f;
        }
        let color = |name: &str| {
            let p = props::find(list, name)?;
            let c = ColorRef::parse_property(p, &mut Vec::new())?;
            self.resources.resolve_color(&c)
        };
        if let Some(c) = color("ColorBorder1") {
            look.border1 = c;
        }
        if let Some(c) = color("ColorBorder2") {
            look.border2 = c;
        }
        // BUG-114 (`skin-library.md` §3d, M5), Antwort 550: Grund der Einträge und des
        // Eintrags unter der Maus, beide über `Texture`
        if let Some(c) = color("ColorItem").filter(|c| c >> 24 != 0) {
            look.background = c;
            look.item_color = Some(c);
        }
        if let Some(c) = color("ColorItemSelected").filter(|c| c >> 24 != 0) {
            look.highlight = c;
            look.item_color_selected = Some(c);
        }
        if let Some(r) = props::value(list, "CornerRadius").and_then(props::parse_int) {
            look.corner_radius = r.max(0);
        }
        let image = |name: &str| {
            let t = TextureRef::parse(props::find(list, name)?);
            let r = self.resources.resolve_texture(&t)?;
            self.image_arc(&r.image)
        };
        look.texture = image("Texture");
        look.gutter = image("TextureGutter");
        look.separator = image("TextureSeparator");
        look.glyphs = image("Glyphs");
        look
    }

    /// `PopupMenu` von Knopf `k`, falls JamPlayer das Menü kennt.
    pub(super) fn popup_menu_of(&self, k: usize) -> Option<PopupMenu> {
        props::value(&self.nodes[k].properties, "PopupMenu").and_then(PopupMenu::parse)
    }

    /// Wert von `PopupMenu` an Knopf `k`, den JamPlayer nicht kennt (wird gemeldet, F6a).
    pub(super) fn unknown_popup_menu(&self, k: usize) -> Option<String> {
        props::value(&self.nodes[k].properties, "PopupMenu")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty() && PopupMenu::parse(v).is_none())
    }

    /// Menü eines Knopfs, der an `<Provider>.ContextMenu` gebunden ist (Dienst `ContextMenu`,
    /// Katalog `prvBookmarks`; BUG-033).
    ///
    /// F6b (BUG-039): Ein Knopf, der an `prvMusicLibraryManager.GroupingPresets` gebunden ist
    /// (Beschriftung über `DisplayValue` bzw. `Action`), öffnet die Liste der
    /// Gruppierungsvorlagen [Vorschlag, Rückfrage 418].
    pub(super) fn context_menu_of(&self, k: usize) -> Option<PopupMenu> {
        self.nodes[k].bindings.iter().find_map(|b| {
            let pin = b.source_pin.trim();
            if pin.eq_ignore_ascii_case("GroupingPresets")
                && b.source
                    .trim()
                    .eq_ignore_ascii_case("prvMusicLibraryManager")
            {
                return Some(PopupMenu::GroupingPresets);
            }
            if !pin.eq_ignore_ascii_case("ContextMenu") {
                return None;
            }
            PopupMenu::of_provider(&b.source).or_else(|| {
                self.is_custom_context_menu(&b.source)
                    .then_some(PopupMenu::Extra(CUSTOM_CONTEXT_MENU))
            })
        })
    }

    /// Ist `source` ein Provider des Skins der Klasse `CustomContextMenu` (R2)?
    pub fn is_custom_context_menu(&self, source: &str) -> bool {
        self.providers
            .get(source.trim())
            .is_some_and(|p| p.class.eq_ignore_ascii_case(CUSTOM_CONTEXT_MENU))
    }

    /// Hat Knopf `k` eine über `Action` gebundene Aktion?
    pub(super) fn has_action_binding(&self, k: usize) -> bool {
        self.nodes[k]
            .bindings
            .iter()
            .any(|b| b.target_pin.eq_ignore_ascii_case("Action") && !b.source.trim().is_empty())
    }

    /// Hat ein Knopf (auch in eingebetteten Formularen) `PopupMenu` = `m`?
    pub fn has_popup_menu(&self, m: PopupMenu) -> bool {
        (0..self.nodes.len())
            .any(|k| self.popup_menu_of(k) == Some(m) || self.context_menu_of(k) == Some(m))
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.has_popup_menu(m))
    }

    /// Menüwunsch für Knopf `k` (Lage unter dem Knopf, §3).
    pub(super) fn button_menu(&self, k: usize) -> Option<MenuRequest> {
        let m = self.popup_menu_of(k).or_else(|| self.context_menu_of(k))?;
        let r: Rect = self.nodes[k].rect;
        // `pmMisc` öffnet oberhalb: obere Kante des Knopfs (F6c)
        let y = if m == PopupMenu::Misc {
            r.y
        } else {
            r.bottom()
        };
        Some(MenuRequest::Button(m, r.x, y))
    }
}
