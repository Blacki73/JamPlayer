//! Synthetischer Test-Skin (nur für Tests, selbst erzeugt, keine fremden Daten): Formular
//! `AIMPMainForm` mit einem Container (Bild mit durchsichtiger und halbdurchsichtiger Ecke),
//! drei Knöpfen und einem Dock-Bereich, in dem das Formular `PlaylistFrame` eingebettet ist.
//! Anfangsgröße 120×58 (oben 50, Playlist 8 hoch nach ihrem Bild).
//!
//! Knöpfe (je 20×20, 4 Einzelbilder [`PLAY_LOOK`], Testversion T3): `Play` bei (30, 10) an
//! `acPlayerPlayPause`, `Exit` bei (60, 10) an `acMainExit`, `Opt` bei (90, 10) an `acQueueManager` (nicht unterstützt; bis F6a `acOptions`)
//! (von JamPlayer nicht unterstützt). T7 (Smoke-Test): `Stop` bei (30, 34) an `acPlayerStop`,
//! `Next` bei (90, 34) an `acPlayerNextTrack`, je 20×14. Freie Fläche z. B. bei (5, 40).
//!
//! U2: [`skin_with_playlist`] legt in `PlaylistFrame` (Bild 120×200 statt 8×8, Fenster also
//! 120×250) eine Playlist 105×200 bei (0, 0) mit Pandemic-Maßen (Kopf 25, Eintrag 32;
//! Schrift Tahoma −9, Bildhöhen bestimmen die Zeilen) und eine Bildlaufleiste 10×200 bei
//! (108, 0). Farben: [`PL_SELECTED`], [`PL_PLAYING`], [`PL_PLAYING_SELECTED`],
//! [`PL_HEADER_SELECTED`]; Hintergrund [`PL_BACKGROUND`].
//!
//! U3: Knopf `MenuBtn` bei (60, 34), 20×14, mit `PopupMenu = pmMainMenu` ohne Aktion; das
//! Schema hat eine Gruppe `menu` ([`MENU_BORDER1`] …, Schrift Tahoma 13).
//!
//! U4: `SpectrumDisplay` „Spec“ bei [`SPECTRUM`] (5 Säulen, Abstand 1, ohne `Skin` und ohne
//! `PeakColumns`: Säulen in [`SPECTRUM_COLOR`], Spitzen in [`SPECTRUM_PEAK`]); gestoppt
//! unsichtbar.
//!
//! U5: [`skin_with_equalizer`] ergänzt den Knopf `EqBtn` bei [`EQ_BUTTON`] (Bindung
//! `EqualizerFrame.Visible` → `Action`) und das Formular `EqualizerFrame` ([`EQ_SIZE`],
//! Hintergrund [`EQ_BACKGROUND`]): senkrechte Schieber `B1`, `B2`, `Pre` (an
//! `prvEqualizer.Band1`, `Band2`, `Preamp`) bei [`EQ_BAND1`], [`EQ_BAND2`], [`EQ_PREAMP`],
//! waagerechter Schieber `Bal` (`prvBalance`) bei [`EQ_BALANCE`], `EqualizerDisplay` bei
//! [`EQ_CURVE`] (Kurve [`EQ_CURVE_COLOR`]), Knopf `Switch` (`acEqualizerSwitch`) bei
//! [`EQ_SWITCH`] und Menüknopf `Presets` (`pmEQPresets`) bei [`EQ_PRESETS`].
//!
//! W2: [`skin_with_forms`] enthält ein kleines `MusicLibraryFrame` ([`ML_SIZE`]): Kopfleiste
//! 20 hoch mit Gruppierungsknopf [`ML_GROUP_BTN`] (`prvMusicLibraryManager.GroupingPresets`),
//! Infotext [`ML_INFO`] (`MLTable.ContentInfo`) und Schließen [`ML_CLOSE`]
//! (`MusicLibraryFrame.Visible`); Fußleiste 20 hoch mit Hinzufügen [`ML_ADD`]
//! (`acMLAddFiles`), Entfernen [`ML_DEL`] (`acMLTableDeleteSelected`) und Suchfeld
//! [`ML_SEARCH`]; dazwischen `MLContent` (`LayoutSplitView`, Teiler [`ML_SPLITTER`] breit) mit
//! dem Baum (`laLeft`, [`ML_TREE_W`] breit) und der Tabelle (`laClient`). Listen ohne Rahmen
//! und Gitter, Zeilenfarben [`ML_ROW1`]/[`ML_ROW2`], Schrift Tahoma −9 weiß.
//!
//! W3: Bewertung und Cover in [`skin_with_forms`]. `Rating` mit Textur `RateStar` (10×10 bzw.
//! 8×8 je Stern, 4 Einzelbilder [`RATE_FRAMES`]: nicht verfügbar, gesetzt, nicht gesetzt,
//! unter der Maus), Bindungen `Mark` → `DisplayValue`, `MarkAvailable` → `Visibility`:
//! Infobox [`INFOBOX_RATING`], Schnellinfo [`QFI_RATING`], Tray-Steuerung [`TRAY_RATING`].
//! `CoverArtDisplay` an `CoverArt` → `DisplayValue`: Hauptfenster [`MAIN_COVER`] (ohne
//! `Skin`), Infobox [`INFOBOX_COVER`], Schnellinfo [`QFI_COVER`], Tray-Steuerung
//! [`TRAY_COVER`] (mit `Skin` `CoverPh`: 3 Einzelbilder, Platzhalter [`COVER_PLACEHOLDER`],
//! durchsichtig, Rahmen [`COVER_FRAME`]; `ContentOffsets` 1,1,1,1). Die Bewertungsbilder der
//! Playlist (`PLmarks`) haben 2 Einzelbilder (0 = keine, 1 = gesetzt, [`PL_MARK_SET`]).
//!
//! W5: `TabControl` `PLTabs` an `prvPlaylistManager.Action` im Container `Top` bei [`PL_TABS`]
//! (Textur `PLTab`, Karten [`PL_TAB_W`] × 10, Einzelbilder [`PL_TAB_FRAMES`]).
#![allow(dead_code)]

use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{write_acs5, Resource, ResourceKind, Skin};

/// Lage der Spektrumanzeige (x, y, w, h).
pub const SPECTRUM: (i32, i32, i32, i32) = (2, 12, 26, 16);
/// Säulenfarbe der Spektrumanzeige.
pub const SPECTRUM_COLOR: [u8; 4] = px(255, 128, 0);
/// Spitzenfarbe der Spektrumanzeige.
pub const SPECTRUM_PEAK: [u8; 4] = px(255, 255, 0);

/// Spektrumanzeige des Test-Skins (U4).
fn spectrum() -> Element {
    let (x, y, w, h) = SPECTRUM;
    let argb = |c: [u8; 4]| {
        let v = 0xFF00_0000u32 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]);
        (v as i32).to_string()
    };
    Element::new("control")
        .attr("class", "SpectrumDisplay")
        .attr("name", "Spec")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", format!("{x},{y},0,0"))
                        .attr("Size", format!("{w},{h}")),
                )
                .child(prop("ColumnsCount", "5"))
                .child(prop("Source", "ssCommon"))
                .child(prop("Color", &argb(SPECTRUM_COLOR)))
                .child(prop("PeakColor", &argb(SPECTRUM_PEAK))),
        )
}

/// Anfangsgröße des Hauptformulars.
pub const SIZE: (u32, u32) = (120, 58);

/// N6: Farben des Filterknopfs der Bibliothekstabelle (ruhend, wirksamer Filter).
pub const ML_FILTER_OFF: [u8; 4] = px(90, 90, 90);
pub const ML_FILTER_ON: [u8; 4] = px(250, 100, 40);

/// Deckende Farbe als BGRA-Pixel.
pub const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

fn image(name: &str, w: u32, h: u32, n: u32, f: impl Fn(u32, u32, u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w * n {
            data.extend_from_slice(&f(x / w, x % w, y));
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w * n,
            height: h,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    Resource {
        kind: ResourceKind::Image,
        name: name.into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn item(class: &str, name: &str, props: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn layout(items: Vec<Element>) -> Element {
    let mut it = Element::new("items");
    it.children = items;
    Element::new("layout").child(it)
}

/// Menü: äußerer Rahmen.
pub const MENU_BORDER1: [u8; 4] = px(0x38, 0x38, 0x38);
/// Menü: innerer Rahmen.
pub const MENU_BORDER2: [u8; 4] = px(0x96, 0x96, 0x96);
/// Menü: `Texture` Einzelbild 0 (normal) und 1 (unter der Maus).
pub const MENU_TEXTURE: [[u8; 4]; 2] = [px(40, 40, 40), px(90, 110, 150)];
/// Menü: Randspalte, Einzelbilder 0…5.
pub const MENU_GUTTER: [[u8; 4]; 6] = [
    px(30, 30, 30),
    px(31, 31, 31),
    px(30, 60, 30),
    px(31, 61, 31),
    px(30, 30, 60),
    px(31, 31, 61),
];
/// Menü: Trennlinie.
pub const MENU_SEPARATOR: [u8; 4] = px(80, 80, 80);
/// Menü: Schriftfarbe normal (ARGB).
pub const MENU_FONT: u32 = 0xFFCB_CBCB;
/// Menü: Schriftfarbe nicht verfügbar (ARGB).
pub const MENU_FONT_DISABLED: u32 = 0xFF80_8080;
/// Menü: Schriftfarbe unter der Maus (ARGB).
pub const MENU_FONT_SELECTED: u32 = 0xFFFF_FFFF;

/// Farbe von Einzelbild k der Menüsymbole (`Glyphs`, 40 Bilder).
pub fn glyph_color(k: u32) -> [u8; 4] {
    px(200, (k * 5) as u8, 100)
}

/// Gruppe `menu` des Schemas (`ui-menus.md` §1).
fn menu_group() -> Element {
    menu_group_with([MENU_FONT, MENU_FONT_DISABLED, MENU_FONT_SELECTED])
}

/// Gruppe `menu` mit den Schriftfarben `Font`, `FontDisabled`, `FontSelected`.
fn menu_group_with([font_c, disabled_c, selected_c]: [u32; 3]) -> Element {
    let nested = |name: &str, children: Vec<Element>| {
        let mut p = Element::new("property").attr("name", name);
        p.children = children;
        p
    };
    let font = |name: &str, c: u32| {
        nested(
            name,
            vec![
                prop("Name", "Tahoma"),
                prop("Height", "13"),
                prop("Color", &c.to_string()),
            ],
        )
    };
    let color = |name: &str, c: [u8; 4]| {
        let v =
            u32::from(c[3]) << 24 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]);
        nested(name, vec![prop("Value", &v.to_string())])
    };
    let mut g = Element::new("menu");
    g.children = vec![
        font("Font", font_c),
        font("FontDisabled", disabled_c),
        font("FontSelected", selected_c),
        color("ColorBorder1", MENU_BORDER1),
        color("ColorBorder2", MENU_BORDER2),
        prop("Texture", "MenuTex"),
        prop("TextureGutter", "MenuGutter"),
        prop("TextureSeparator", "MenuSep"),
        prop("Glyphs", "MenuGlyphs"),
    ];
    g
}

/// Bilder der Gruppe `menu`.
fn menu_images() -> Vec<Resource> {
    vec![
        image("MenuTex", 75, 20, 2, |k, _, _| MENU_TEXTURE[k as usize]),
        image("MenuGutter", 25, 20, 6, |k, _, _| MENU_GUTTER[k as usize]),
        image("MenuSep", 100, 5, 1, |_, _, y| {
            if y == 2 {
                MENU_SEPARATOR
            } else {
                MENU_TEXTURE[0]
            }
        }),
        image("MenuGlyphs", 16, 16, 40, |k, _, _| glyph_color(k)),
    ]
}

/// Knopf mit `PopupMenu` (ohne Aktion).
fn menu_button(name: &str, (x, y, w, h): (i32, i32, i32, i32), popup: &str) -> Element {
    Element::new("control")
        .attr("class", "Button")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", format!("{x},{y},0,0"))
                        .attr("Size", format!("{w},{h}")),
                )
                .child(prop("Skin", "Play"))
                .child(prop("FramesPerState", "4"))
                .child(prop("PopupMenu", popup)),
        )
}

/// Einzelbilder der Knöpfe: normal, Maus darüber, gedrückt, nicht verfügbar.
pub const PLAY_LOOK: [[u8; 4]; 4] = [px(0, 160, 0), px(0, 200, 0), px(0, 100, 0), px(50, 50, 50)];

/// Knopf `name` bei (x, 10), 20×20, gebunden an die Aktion `action`.
fn button(name: &str, x: i32, action: &str) -> Element {
    button_at(name, (x, 10, 20, 20), action)
}

/// Knopf `name` bei (x, y) in der Größe w×h, gebunden an die Aktion `action`.
fn button_at(name: &str, (x, y, w, h): (i32, i32, i32, i32), action: &str) -> Element {
    Element::new("control")
        .attr("class", "Button")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", format!("{x},{y},0,0"))
                        .attr("Size", format!("{w},{h}")),
                )
                .child(prop("Skin", "Play"))
                .child(prop("FramesPerState", "4"))
                .child(
                    Element::new("property").attr("name", "Bindings").child(
                        Element::new("link")
                            .attr("Source", action)
                            .attr("SourcePin", "Action")
                            .attr("TargetPin", "Action"),
                    ),
                ),
        )
}

/// U5: Knopf zum Öffnen des Equalizers im Hauptfenster.
pub const EQ_BUTTON: (i32, i32, i32, i32) = (5, 34, 20, 14);
/// U5: Größe von `EqualizerFrame`.
pub const EQ_SIZE: (u32, u32) = (120, 60);
/// U5: Hintergrund von `EqualizerFrame`.
pub const EQ_BACKGROUND: [u8; 4] = px(20, 20, 30);
/// U5: Schieber Band 1, Band 2, Vorverstärkung (senkrecht), Balance (waagerecht).
pub const EQ_BAND1: (i32, i32, i32, i32) = (10, 5, 8, 40);
pub const EQ_BAND2: (i32, i32, i32, i32) = (25, 5, 8, 40);
pub const EQ_PREAMP: (i32, i32, i32, i32) = (40, 5, 8, 40);
pub const EQ_BALANCE: (i32, i32, i32, i32) = (5, 50, 50, 8);
/// U5: Equalizer-Kurve und ihre Farbe.
pub const EQ_CURVE: (i32, i32, i32, i32) = (60, 5, 55, 21);
pub const EQ_CURVE_COLOR: [u8; 4] = px(255, 0, 0);
/// U5: Hintergrund der Kurve.
pub const EQ_CURVE_BG: [u8; 4] = px(60, 60, 60);
/// U5: Ein/Aus und Menü der Voreinstellungen.
pub const EQ_SWITCH: (i32, i32, i32, i32) = (60, 34, 20, 14);
pub const EQ_PRESETS: (i32, i32, i32, i32) = (90, 34, 20, 14);
/// U5: Schieberbahn und Schieber.
pub const EQ_TRACK: [u8; 4] = px(0, 0, 90);
pub const EQ_THUMB: [u8; 4] = px(250, 250, 250);

/// Steuerelement mit Lage und optionaler Bindung an `Action`.
fn control_at(
    class: &str,
    name: &str,
    (x, y, w, h): (i32, i32, i32, i32),
    props: Vec<Element>,
    bind: Option<(&str, &str)>,
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}")),
    );
    p.children.extend(props);
    if let Some((s, pin)) = bind {
        p = p.child(
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", s)
                    .attr("SourcePin", pin)
                    .attr("TargetPin", "Action"),
            ),
        );
    }
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

/// Wie [`skin`], mit Equalizer-Fenster (U5).
pub fn skin_with_equalizer() -> Skin {
    let mut s = skin_variant_eq(None, None, true, false);
    let argb = |c: [u8; 4]| {
        let v = 0xFF00_0000u32 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]);
        (v as i32).to_string()
    };
    let slider = |name: &str, r, pin: &str, src: &str| {
        control_at(
            "Slider",
            name,
            r,
            vec![prop("Skin", "EqTrack"), prop("SkinThumb", "EqThumb")],
            Some((src, pin)),
        )
    };
    let mut c = item(
        "LayoutContainer",
        "EQ",
        vec![prop("Alignment", "laClient"), prop("Texture", "EqBg")],
    );
    c.children.push(
        Element::new("controls")
            .child(slider("B1", EQ_BAND1, "Band1", "prvEqualizer"))
            .child(slider("B2", EQ_BAND2, "Band2", "prvEqualizer"))
            .child(slider("Pre", EQ_PREAMP, "Preamp", "prvEqualizer"))
            .child(slider("Bal", EQ_BALANCE, "Action", "prvBalance"))
            .child(control_at(
                "EqualizerDisplay",
                "Curve",
                EQ_CURVE,
                vec![
                    prop("Skin", "EqCurveBg"),
                    prop("ColorCurve", &argb(EQ_CURVE_COLOR)),
                    prop("ColorPreamp", &argb(px(0, 0, 255))),
                ],
                Some(("prvEqualizer", "Curve")),
            ))
            .child(button_at("Switch", EQ_SWITCH, "acEqualizerSwitch"))
            .child(menu_button("Presets", EQ_PRESETS, "pmEQPresets")),
    );
    let eq = layout(vec![c]);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "EqualizerFrame".into(),
        data: write_sxml(&eq).unwrap(),
    });
    let (w, h) = EQ_SIZE;
    s.resources
        .push(image("EqBg", w, h, 1, |_, _, _| EQ_BACKGROUND));
    s.resources.push(image(
        "EqCurveBg",
        EQ_CURVE.2 as u32,
        EQ_CURVE.3 as u32,
        1,
        |_, _, _| EQ_CURVE_BG,
    ));
    s.resources
        .push(image("EqTrack", 4, 4, 1, |_, _, _| EQ_TRACK));
    s.resources
        .push(image("EqThumb", 8, 6, 1, |_, _, _| EQ_THUMB));
    s
}

/// [`skin_with_equalizer`] als ACS5-Datei.
pub fn acs5_equalizer() -> Vec<u8> {
    write_acs5(&skin_with_equalizer(), &[7u8; 16]).unwrap().data
}

/// Der Test-Skin als Modell.
pub fn skin() -> Skin {
    skin_variant(None, None)
}

/// Höhe des Playlist-Bereichs in [`skin_with_playlist`].
pub const PL_HEIGHT: i32 = 200;
/// Breite der Playlist in [`skin_with_playlist`].
pub const PL_WIDTH: i32 = 105;
/// Fläche eines ausgewählten Eintrags.
pub const PL_SELECTED: [u8; 4] = px(75, 75, 75);
/// Laufender Titel, nicht ausgewählt.
pub const PL_PLAYING: [u8; 4] = px(55, 55, 55);
/// Schriftfarbe des laufenden Eintrags (`ItemLine1Fonts.Playing`, X5: aktuelle Liedtextzeile).
pub const PL_PLAYING_FONT: [u8; 4] = px(250, 210, 40);
/// Laufender Titel, ausgewählt.
pub const PL_PLAYING_SELECTED: [u8; 4] = px(90, 90, 90);
/// Ausgewählter Gruppenkopf.
pub const PL_HEADER_SELECTED: [u8; 4] = px(70, 80, 90);
/// Hintergrund der Playlist.
pub const PL_BACKGROUND: [u8; 4] = px(16, 32, 48);

/// Wie [`skin`], mit Playlist und Bildlaufleiste im eingebetteten Formular (U2).
pub fn skin_with_playlist() -> Skin {
    playlist_variant(PL_HEIGHT, Vec::new())
}

/// V4: Höhe der Playlist in [`skin_with_search`].
pub const SEARCH_PL_HEIGHT: i32 = 150;
/// V4: Suchfeld `QS` (`SearchEdit`, Tahoma −9 weiß) im Playlist-Formular.
pub const SEARCH_EDIT: (i32, i32, i32, i32) = (0, 152, 105, 16);
/// V4: `WaveformDisplay` „Wave“ (Inhalt [`WAVE_COLOR`], ohne `Skin`).
pub const WAVE: (i32, i32, i32, i32) = (0, 170, 60, 28);
/// V4: Farbe der Wellenform.
pub const WAVE_COLOR: [u8; 4] = px(0, 255, 0);
/// V4: `VisualDisplay` „Vis“ (`Skin` [`VIS_SKIN`]).
pub const VIS: (i32, i32, i32, i32) = (62, 170, 46, 28);
/// V4: Farbe des `Skin` der `VisualDisplay`.
pub const VIS_SKIN: [u8; 4] = px(90, 90, 90);

/// V4: wie [`skin_with_playlist`], die Playlist nur [`SEARCH_PL_HEIGHT`] hoch; darunter
/// Suchfeld [`SEARCH_EDIT`], Wellenform [`WAVE`] und Visualisierung [`VIS`].
pub fn skin_with_search() -> Skin {
    let argb = |c: [u8; 4]| {
        (u32::from(c[3]) << 24 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]))
            .to_string()
    };
    let nested = |name: &str, children: Vec<Element>| {
        let mut p = Element::new("property").attr("name", name);
        p.children = children;
        p
    };
    let font = nested(
        "Font",
        vec![
            prop("Name", "Tahoma"),
            prop("Height", "-9"),
            prop("Color", "-1"),
        ],
    );
    let extra = vec![
        control_at("SearchEdit", "QS", SEARCH_EDIT, vec![font], None),
        control_at(
            "WaveformDisplay",
            "Wave",
            WAVE,
            vec![
                nested("ColorContent", vec![prop("Value", &argb(WAVE_COLOR))]),
                nested("ColorBackground", vec![prop("Value", "0")]),
            ],
            None,
        ),
        control_at(
            "VisualDisplay",
            "Vis",
            VIS,
            vec![prop("Skin", "VisBg")],
            None,
        ),
    ];
    let mut s = playlist_variant(SEARCH_PL_HEIGHT, extra);
    s.resources
        .push(image("VisBg", VIS.2 as u32, VIS.3 as u32, 1, |_, _, _| {
            VIS_SKIN
        }));
    s
}

/// [`skin_with_search`] als ACS5-Datei.
pub fn acs5_search() -> Vec<u8> {
    write_acs5(&skin_with_search(), &[7u8; 16]).unwrap().data
}

/// Playlist der Höhe `list_h` mit Leiste und weiteren Steuerelementen `extra`.
fn playlist_variant(list_h: i32, extra: Vec<Element>) -> Skin {
    let mut s = skin_variant(None, None);
    let argb = |c: [u8; 4]| {
        (u32::from(c[3]) << 24 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]))
            .to_string()
    };
    let nested = |name: &str, children: Vec<Element>| {
        let mut p = Element::new("property").attr("name", name);
        p.children = children;
        p
    };
    let color = |name: &str, c: [u8; 4]| nested(name, vec![prop("Value", &argb(c))]);
    let font = |state: &str, color: &str| {
        nested(
            state,
            vec![
                prop("Name", "Tahoma"),
                prop("Height", "-9"),
                prop("Color", color),
            ],
        )
    };
    let fonts = |group: &str| {
        let mut v = vec![font("Normal", "-1")];
        // X5: Schriftfarbe des laufenden Eintrags (ARGB als Zahl mit Vorzeichen wie `-1`)
        if group == "ItemLine1Fonts" {
            let [b, g, r, a] = PL_PLAYING_FONT;
            let c = u32::from_be_bytes([a, r, g, b]) as i32;
            v.push(font("Playing", &c.to_string()));
        }
        nested(group, v)
    };
    let place = |x: i32, w: i32| {
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},0,0,0"))
            .attr("Size", format!("{w},{list_h}"))
    };
    let mut res = Element::new("property").attr("name", "Resources");
    res.children = vec![
        fonts("HeaderFonts"),
        fonts("ItemLine1Fonts"),
        fonts("ItemLine2Fonts"),
        prop("HeaderSwitches", "PLhsw"),
        prop("ItemSwitches", "PLisw"),
        prop("ItemMarks", "PLmarks"),
        prop("HeaderExpandButtons", "PLbtn"),
        nested(
            "ItemBackgroundColors",
            vec![
                color("Normal", [0; 4]),
                color("Selected", PL_SELECTED),
                color("Playing", PL_PLAYING),
                color("PlayingSelected", PL_PLAYING_SELECTED),
            ],
        ),
        nested(
            "HeaderBackgroundColors",
            vec![color("Selected", PL_HEADER_SELECTED)],
        ),
        color("FocusRectColor", px(165, 165, 165)),
        color("BackgroundColor", PL_BACKGROUND),
    ];
    let list = Element::new("control")
        .attr("link", "Playlist")
        .attr("name", "PLList")
        .child(
            Element::new("properties")
                .child(place(0, PL_WIDTH))
                .child(res),
        );
    let bindings = Element::new("property").attr("name", "Bindings").child(
        Element::new("link")
            .attr("Source", "PLList")
            .attr("SourcePin", "Viewport")
            .attr("TargetPin", "Action"),
    );
    let bar = Element::new("control")
        .attr("class", "ScrollBar")
        .attr("name", "PLBar")
        .child(
            Element::new("properties")
                .child(place(108, 10))
                .child(prop("SkinThumb", "PLthumb"))
                .child(bindings),
        );
    let mut pl = item(
        "LayoutContainer",
        "PL",
        vec![prop("Alignment", "laClient"), prop("Texture", "PL")],
    );
    let mut controls = Element::new("controls").child(list).child(bar);
    controls.children.extend(extra);
    pl.children.push(controls);
    let playlist = layout(vec![pl]);
    for r in &mut s.resources {
        match (r.kind, r.name.as_str()) {
            (ResourceKind::Layout, "PlaylistFrame") => r.data = write_sxml(&playlist).unwrap(),
            (ResourceKind::Image, "PL") => {
                *r = image("PL", 120, PL_HEIGHT as u32, 1, |_, _, _| PL_BACKGROUND)
            }
            _ => {}
        }
    }
    s.resources.extend([
        image("PLhsw", 16, 12, 2, |k, _, _| px(1, 1, 1 + k as u8)),
        image("PLisw", 16, 13, 2, |k, _, _| px(2, 2, 2 + k as u8)),
        image("PLmarks", 9, 14, 2, |k, _, _| {
            if k == 0 {
                px(3, 3, 3)
            } else {
                PL_MARK_SET
            }
        }),
        image("PLbtn", 10, 9, 2, |k, _, _| {
            if k == 0 {
                px(200, 0, 0)
            } else {
                px(0, 200, 0)
            }
        }),
        image("PLthumb", 10, 8, 1, |_, _, _| px(0, 0, 220)),
    ]);
    s
}

/// W3: Farbe des gesetzten Bewertungsbilds der Playlist (`PLmarks` Einzelbild 1).
pub const PL_MARK_SET: [u8; 4] = px(250, 200, 0);
/// W3: Einzelbilder der Bewertungssterne (`RateStar`): nicht verfügbar, gesetzt, nicht
/// gesetzt, unter der Maus.
pub const RATE_FRAMES: [[u8; 4]; 4] = [
    px(5, 5, 5),
    px(255, 200, 0),
    px(110, 110, 110),
    px(255, 255, 255),
];
/// W3: Platzhalter (`CoverPh` Einzelbild 0) und Rahmen (Einzelbild 2, äußerste Pixel).
pub const COVER_PLACEHOLDER: [u8; 4] = px(80, 80, 80);
pub const COVER_FRAME: [u8; 4] = px(0, 200, 200);
/// W3: Cover im Hauptfenster (oben rechts, ohne `Skin`).
pub const MAIN_COVER: (i32, i32, i32, i32) = (111, 10, 9, 20);
/// W5: Registerkarten der Playlists im Hauptfenster (`TabControl` an
/// `prvPlaylistManager.Action`, oben links), Karten je [`PL_TAB_W`] × 10 ohne Schrift.
pub const PL_TABS: (i32, i32, i32, i32) = (0, 0, 110, 10);
/// W5: Breite einer Registerkarte (Einzelbild der Textur `PLTab`).
pub const PL_TAB_W: i32 = 50;
/// W5: Einzelbilder der Registerkarten: inaktiv, aktiv.
pub const PL_TAB_FRAMES: [[u8; 4]; 2] = [px(90, 0, 90), px(180, 0, 180)];
/// W3: Cover und Bewertung der Infobox (unter den Knöpfen; Stern 10×10, Element 50 breit).
pub const INFOBOX_COVER: (i32, i32, i32, i32) = (4, 58, 36, 36);
pub const INFOBOX_RATING: (i32, i32, i32, i32) = (44, 70, 10, 10);
/// W3: Cover und Bewertung der Schnellinfo (Stern 8×8).
pub const QFI_COVER: (i32, i32, i32, i32) = (110, 4, 26, 32);
pub const QFI_RATING: (i32, i32, i32, i32) = (30, 26, 8, 8);
/// W3: Cover und Bewertung der Tray-Steuerung (Stern 8×8).
pub const TRAY_COVER: (i32, i32, i32, i32) = (4, 28, 14, 14);
pub const TRAY_RATING: (i32, i32, i32, i32) = (20, 31, 8, 8);

/// W3: `Rating` an `source.Mark` (Wert) und `source.MarkAvailable` (Sichtbarkeit); Stern
/// `r.2`×`r.3`, Element 5 Sterne breit.
fn rating_ctl(name: &str, (x, y, w, h): (i32, i32, i32, i32), source: &str) -> Element {
    let link = |pin: &str, target: &str| {
        Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target)
    };
    Element::new("control")
        .attr("class", "Rating")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", format!("{x},{y},0,0"))
                        .attr("Size", format!("{w},{h}")),
                )
                .child(prop("Skin", if w == 10 { "RateStar" } else { "RateStarS" }))
                .child(
                    Element::new("property")
                        .attr("name", "Bindings")
                        .child(link("Mark", "DisplayValue"))
                        .child(link("MarkAvailable", "Visibility")),
                ),
        )
}

/// W3: `CoverArtDisplay` an `source.CoverArt`; mit `skin` die Textur `CoverPh`.
fn cover_ctl(name: &str, r: (i32, i32, i32, i32), source: &str, skin: bool) -> Element {
    let props = if skin {
        vec![prop("Skin", "CoverPh"), prop("ContentOffsets", "1,1,1,1")]
    } else {
        Vec::new()
    };
    bound_at(
        "CoverArtDisplay",
        name,
        r,
        props,
        (source, "CoverArt", "DisplayValue"),
    )
}

/// V3: Größe des Formulars `InfoBoxWindow` in [`skin_with_forms`] (W3: 100 hoch für Cover und
/// Bewertung).
pub const INFOBOX_SIZE: (u32, u32) = (160, 100);
/// V3: Hintergrund der Infobox.
pub const INFOBOX_BG: [u8; 4] = px(20, 60, 20);
/// V3: Knöpfe der Infobox (Tags bearbeiten, Info kopieren, Datei kopieren, Schließen).
pub const INFOBOX_BUTTONS: [(i32, i32, i32, i32); 4] = [
    (4, 40, 20, 14),
    (28, 40, 20, 14),
    (52, 40, 20, 14),
    (136, 40, 20, 14),
];
/// V3: Titelzeile der Infobox (`prvPlayingFileInfo.FileInfo`, Vorlage `%Title`).
pub const INFOBOX_TITLE: (i32, i32, i32, i32) = (4, 4, 150, 14);
/// V3: Größe der Schnellinfo `QFI`.
pub const QFI_SIZE: (u32, u32) = (140, 40);
/// V3: Hintergrund der Schnellinfo.
pub const QFI_BG: [u8; 4] = px(60, 20, 20);
/// V3: Schließen-Knopf der Schnellinfo (`prvQFI.ActionClose`).
pub const QFI_CLOSE: (i32, i32, i32, i32) = (4, 22, 20, 14);
/// V3: Größe der Tray-Steuerung `TrayControl` (W3: 44 hoch für Cover und Bewertung).
pub const TRAY_SIZE: (u32, u32) = (100, 44);
/// V3: Hintergrund der Tray-Steuerung.
pub const TRAY_BG: [u8; 4] = px(20, 20, 60);
/// V3: Pegel links/rechts (`Gauge`, `gkSequence`, 3 Einzelbilder).
pub const TRAY_GAUGES: [(i32, i32, i32, i32); 2] = [(4, 4, 40, 8), (4, 16, 40, 8)];
/// V3: Farben der Pegel-Einzelbilder 0…2.
pub const GAUGE_FRAMES: [[u8; 4]; 3] = [px(0, 0, 0), px(0, 128, 0), px(0, 255, 0)];
/// V3: Knöpfe der Tray-Steuerung (Wiederherstellen, Anheften, Im Vordergrund).
pub const TRAY_BUTTONS: [(i32, i32, i32, i32); 3] =
    [(50, 4, 14, 14), (66, 4, 14, 14), (82, 4, 14, 14)];

/// Element mit einer Bindung `source.pin` → `target`.
fn bound_at(
    class: &str,
    name: &str,
    (x, y, w, h): (i32, i32, i32, i32),
    props: Vec<Element>,
    (source, pin, target): (&str, &str, &str),
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}")),
    );
    p.children.extend(props);
    p = p.child(
        Element::new("property").attr("name", "Bindings").child(
            Element::new("link")
                .attr("Source", source)
                .attr("SourcePin", pin)
                .attr("TargetPin", target),
        ),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

/// V5: Leiste des Liedtexts der Infobox (x, y, w, h im Fenster), sichtbar nur bei mehr Zeilen
/// als Platz (Antwort 212).
pub const INFOBOX_LYRICS_BAR: (i32, i32, i32, i32) = (144, 20, 10, 14);

/// Wie [`simple_form`], mit weiteren Hintergrundobjekten `items` im Container.
fn simple_form_items(
    name: &str,
    bg: &str,
    controls: Vec<Element>,
    items: Vec<Element>,
) -> Vec<Resource> {
    let mut c = item(
        "LayoutContainer",
        name,
        vec![prop("Alignment", "laClient"), prop("Texture", bg)],
    );
    let mut ctl = Element::new("controls");
    ctl.children = controls;
    c.children.push(ctl);
    let mut it = Element::new("items");
    it.children = items;
    c.children.push(it);
    vec![Resource {
        kind: ResourceKind::Layout,
        name: name.into(),
        data: write_sxml(&layout(vec![c])).unwrap(),
    }]
}

/// Formular aus einem Container mit Textur `bg` und den Steuerelementen `controls`.
fn simple_form(name: &str, bg: &str, controls: Vec<Element>) -> Resource {
    let mut c = item(
        "LayoutContainer",
        name,
        vec![prop("Alignment", "laClient"), prop("Texture", bg)],
    );
    let mut ctl = Element::new("controls");
    ctl.children = controls;
    c.children.push(ctl);
    Resource {
        kind: ResourceKind::Layout,
        name: name.into(),
        data: write_sxml(&layout(vec![c])).unwrap(),
    }
}

/// V3: [`skin_with_playlist`] mit den Formularen `InfoBoxWindow` ([`INFOBOX_SIZE`]: Titel,
/// Liedtext, vier Knöpfe), `QFI` ([`QFI_SIZE`]: Dateiname, Schließen) und `TrayControl`
/// ([`TRAY_SIZE`]: zwei Pegel, Knöpfe Wiederherstellen/Anheften/Im Vordergrund).
pub fn skin_with_forms() -> Skin {
    skin_with_forms_qfi("prvQFI")
}

/// R2c (BUG-055): wie [`skin_with_forms`], die Schnellinfo mit Quelle `qfi` (z. B.
/// `prvPlayingFileInfo` wie ein Skin, der sie an die Wiedergabe bindet).
pub fn skin_with_forms_qfi(qfi: &str) -> Skin {
    let mut s = skin_with_playlist();
    let text = |name: &str, r, template: &str, src: (&str, &str, &str)| {
        let mut props = vec![Element::new("property")
            .attr("name", "Font")
            .child(prop("Color", "-1"))];
        if !template.is_empty() {
            props.push(prop("Template", template));
        }
        bound_at("TextDisplay", name, r, props, src)
    };
    let btn = |name: &str, r, src: &str, pin: &str| {
        bound_at(
            "Button",
            name,
            r,
            vec![prop("Skin", "Play"), prop("FramesPerState", "4")],
            (src, pin, "Action"),
        )
    };
    let b = INFOBOX_BUTTONS;
    // V5 (Antwort 212): Liedtext in einem `LayoutScrollView`, Leiste in einem Container
    // `laRight`, beide an `IBLyricsArea.ScrollBarVert`
    let lyrics_box = {
        let bind = |source: &str, pin: &str, target: &str| {
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", source)
                    .attr("SourcePin", pin)
                    .attr("TargetPin", target),
            )
        };
        let mut bar = item(
            "LayoutContainer",
            "IBLyricsBar",
            vec![
                prop("Alignment", "laRight"),
                prop("SizeMinimal", &format!("{},0", INFOBOX_LYRICS_BAR.2)),
                bind("IBLyricsArea", "ScrollBarVert", "Visibility"),
            ],
        );
        bar.children.push(Element::new("controls").child(bound_at(
            "ScrollBar",
            "IBLyricsScroll",
            (0, 0, INFOBOX_LYRICS_BAR.2, INFOBOX_LYRICS_BAR.3),
            vec![prop("SkinThumb", "PLthumb")],
            ("IBLyricsArea", "ScrollBarVert", "Action"),
        )));
        let mut area = item(
            "LayoutScrollView",
            "IBLyricsArea",
            vec![prop("Alignment", "laClient")],
        );
        area.children.push(Element::new("controls").child(text(
            "IBLyrics",
            (0, 0, 150, 14),
            "",
            ("prvPlayingFileInfo", "LiveLyrics", "DisplayValue"),
        )));
        let mut lb = item(
            "LayoutContainer",
            "IBLyricsBox",
            vec![
                prop("Alignment", "laTop"),
                prop("AlignmentMargins", "4,20,6,0"),
                prop("SizeMinimal", "0,14"),
                prop("SizeMaximal", "0,14"),
            ],
        );
        lb.children
            .push(Element::new("items").child(bar).child(area));
        lb
    };
    let mut ib = simple_form_items(
        "InfoBoxWindow",
        "IBBg",
        vec![
            text(
                "IBTitle",
                INFOBOX_TITLE,
                "%Title",
                ("prvPlayingFileInfo", "FileInfo", "DisplayValue"),
            ),
            btn("IBEdit", b[0], "acPlayableFileShowQTE", "Action"),
            btn(
                "IBCopyInfo",
                b[1],
                "acPlayableFileCopyInfoToClipboard",
                "Action",
            ),
            btn(
                "IBCopyFile",
                b[2],
                "acPlayableFileCopyFileToClipboard",
                "Action",
            ),
            btn("IBClose", b[3], "InfoBoxWindow", "Visible"),
            cover_ctl("IBCover", INFOBOX_COVER, "prvPlayingFileInfo", true),
            rating_ctl("IBRating", INFOBOX_RATING, "prvPlayingFileInfo"),
        ],
        vec![lyrics_box],
    );
    s.resources.push(ib.remove(0));
    s.resources.push(simple_form(
        "QFI",
        "QFIBg",
        vec![
            text(
                "QName",
                (4, 4, 100, 14),
                "",
                (qfi, "FileName", "DisplayValue"),
            ),
            btn("QClose", QFI_CLOSE, "prvQFI", "ActionClose"),
            cover_ctl("QCover", QFI_COVER, qfi, true),
            rating_ctl("QRating", QFI_RATING, qfi),
        ],
    ));
    let gauge = |name: &str, r, pin: &str| {
        bound_at(
            "Gauge",
            name,
            r,
            vec![prop("Skin", "Gauge"), prop("Kind", "gkSequence")],
            ("prvVisual", pin, "DisplayValue"),
        )
    };
    let t = TRAY_BUTTONS;
    s.resources.push(simple_form(
        "TrayControl",
        "TrayBg",
        vec![
            gauge("GL", TRAY_GAUGES[0], "LevelL"),
            gauge("GR", TRAY_GAUGES[1], "LevelR"),
            btn("TRestore", t[0], "TrayControl", "RestoreFromTray"),
            btn("TPin", t[1], "TrayControl", "Pin"),
            btn("TTop", t[2], "TrayControl", "StayOnTop"),
            cover_ctl("TCover", TRAY_COVER, "prvPlayingFileInfo", true),
            rating_ctl("TRating", TRAY_RATING, "prvPlayingFileInfo"),
        ],
    ));
    let (iw, ih) = INFOBOX_SIZE;
    let (qw, qh) = QFI_SIZE;
    let (tw, th) = TRAY_SIZE;
    s.resources.extend([
        image("IBBg", iw, ih, 1, |_, _, _| INFOBOX_BG),
        image("QFIBg", qw, qh, 1, |_, _, _| QFI_BG),
        image("TrayBg", tw, th, 1, |_, _, _| TRAY_BG),
        image("Gauge", 40, 8, 3, |k, _, _| GAUGE_FRAMES[k as usize]),
        // W3: Bewertung und Cover
        image("RateStar", 10, 10, 4, |k, _, _| RATE_FRAMES[k as usize]),
        image("RateStarS", 8, 8, 4, |k, _, _| RATE_FRAMES[k as usize]),
        // W5: Registerkarten der Playlists
        image("PLTab", PL_TAB_W as u32, 10, 2, |k, _, _| {
            PL_TAB_FRAMES[k as usize]
        }),
        image("CoverPh", 36, 36, 3, |k, x, y| match k {
            0 => COVER_PLACEHOLDER,
            1 => [0; 4],
            _ if x == 0 || y == 0 || x == 35 || y == 35 => COVER_FRAME,
            _ => [0; 4],
        }),
    ]);
    // W3: Cover im Hauptfenster (oben rechts im Container `Top`)
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "AIMPMainForm" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let mut tab_opts = Element::new("property").attr("name", "TabsOptions");
            tab_opts.children.push(prop("Skin", "PLTab"));
            let ok = add_control(
                &mut root,
                "Top",
                cover_ctl("MainCover", MAIN_COVER, "prvPlayingFileInfo", false),
            ) && add_control(
                &mut root,
                "Top",
                bound_at(
                    "TabControl",
                    "PLTabs",
                    PL_TABS,
                    vec![tab_opts],
                    ("prvPlaylistManager", "Action", "Action"),
                ),
            );
            if ok {
                r.data = write_sxml(&root).unwrap();
            }
        }
    }
    // W2: Musikbibliothek
    s.resources.extend(ml_form());
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "Schema" {
            let mut forms = Element::new("forms");
            for f in [
                "AIMPMainForm",
                "PlaylistFrame",
                "InfoBoxWindow",
                "QFI",
                "TrayControl",
            ] {
                forms = forms.child(Element::new("form").attr("name", f));
            }
            let (mw, mh) = ML_SIZE;
            forms = forms.child(
                Element::new("form")
                    .attr("name", "MusicLibraryFrame")
                    .child(
                        Element::new("properties")
                            .child(prop("InitialSize", &format!("{mw},{mh}")))
                            // BUG-125: Bibliotheksfenster beim ersten Start zu (sonst nach
                            // `InitialVisible` offen); die Tests öffnen es selbst
                            .child(prop("InitialVisible", "False")),
                    ),
            );
            let schema = Element::new("skin")
                .child(Element::new("properties").child(menu_group()))
                .child(forms);
            r.data = write_sxml(&schema).unwrap();
        }
    }
    s
}

/// Steuerelement `ctl` an den Container `name` (unter `controls`) anhängen; `true`, wenn er
/// gefunden wurde.
fn add_control(e: &mut Element, name: &str, ctl: Element) -> bool {
    if e.name == "item" && e.get_attr("name") == Some(name) {
        if let Some(c) = e.children.iter_mut().find(|c| c.name == "controls") {
            c.children.push(ctl);
        } else {
            e.children.push(Element::new("controls").child(ctl));
        }
        return true;
    }
    match e.children.iter_mut().find(|c| contains_item(c, name)) {
        Some(c) => add_control(c, name, ctl),
        None => false,
    }
}

fn contains_item(e: &Element, name: &str) -> bool {
    (e.name == "item" && e.get_attr("name") == Some(name))
        || e.children.iter().any(|c| contains_item(c, name))
}

/// W2: Größe des Formulars `MusicLibraryFrame` in [`skin_with_forms`].
pub const ML_SIZE: (u32, u32) = (300, 200);
/// W2: Hintergrund des Bibliotheksfensters.
pub const ML_BG: [u8; 4] = px(15, 15, 35);
/// W2: Zeilenfarben der Listen (gerade/ungerade).
pub const ML_ROW1: [u8; 4] = px(30, 30, 30);
pub const ML_ROW2: [u8; 4] = px(40, 40, 40);
/// W2: Breite des Baums und des Teilers.
pub const ML_TREE_W: i32 = 100;
pub const ML_SPLITTER: i32 = 4;
/// W2: Farbe des Teilers.
pub const ML_SPLIT_COLOR: [u8; 4] = px(200, 200, 0);
/// W2: Knöpfe und Felder (x, y, w, h im Fenster; Kopf- und Fußleiste je 20 hoch).
pub const ML_GROUP_BTN: (i32, i32, i32, i32) = (2, 2, 60, 16);
/// N0 (BUG-082): Reiter der Datenquellen (`TabControl` an
/// `prvMusicLibraryManager.DataSources`), nur in [`acs5_forms_embedded_ml`].
pub const ML_TABS: (i32, i32, i32, i32) = (66, 2, 210, 16);
pub const ML_INFO: (i32, i32, i32, i32) = (66, 3, 150, 14);
pub const ML_CLOSE: (i32, i32, i32, i32) = (280, 2, 16, 16);
pub const ML_ADD: (i32, i32, i32, i32) = (2, 182, 16, 16);
pub const ML_DEL: (i32, i32, i32, i32) = (20, 182, 16, 16);
pub const ML_SEARCH: (i32, i32, i32, i32) = (40, 182, 120, 16);

/// W2: Formular `MusicLibraryFrame` (siehe Moduldoku).
fn ml_form() -> Vec<Resource> {
    let argb = |c: [u8; 4]| {
        (u32::from(c[3]) << 24 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]))
            .to_string()
    };
    let nested = |name: &str, children: Vec<Element>| {
        let mut p = Element::new("property").attr("name", name);
        p.children = children;
        p
    };
    let font = |name: &str| {
        nested(
            name,
            vec![
                prop("Name", "Tahoma"),
                prop("Height", "-9"),
                prop("Color", "-1"),
            ],
        )
    };
    let color = |name: &str, c: [u8; 4]| nested(name, vec![prop("Value", &argb(c))]);
    let btn = |name: &str, r: (i32, i32, i32, i32), src: &str, pin: &str| {
        bound_at(
            "Button",
            name,
            r,
            vec![prop("Skin", "Play"), prop("FramesPerState", "4")],
            (src, pin, "Action"),
        )
    };
    // Kopf- und Fußleiste: Lage relativ zur Leiste
    let in_bar = |r: (i32, i32, i32, i32), y0: i32| (r.0, r.1 - y0, r.2, r.3);
    let bar = |name: &str, align: &str, controls: Vec<Element>| {
        let mut c = item(
            "LayoutContainer",
            name,
            vec![
                prop("Alignment", align),
                prop("SizeMinimal", "0,20"),
                prop("SizeMaximal", "0,20"),
            ],
        );
        let mut ctl = Element::new("controls");
        ctl.children = controls;
        c.children.push(ctl);
        c
    };
    let head = bar(
        "MLHead",
        "laTop",
        vec![
            btn(
                "MLGroupBtn",
                ML_GROUP_BTN,
                "prvMusicLibraryManager",
                "GroupingPresets",
            ),
            bound_at(
                "TextDisplay",
                "MLInfo",
                ML_INFO,
                vec![Element::new("property")
                    .attr("name", "Font")
                    .child(prop("Color", "-1"))],
                ("MLTable", "ContentInfo", "DisplayValue"),
            ),
            btn("MLClose", ML_CLOSE, "MusicLibraryFrame", "Visible"),
        ],
    );
    let foot_y = ML_SIZE.1 as i32 - 20;
    let foot = bar(
        "MLFoot",
        "laBottom",
        vec![
            btn("MLAdd", in_bar(ML_ADD, foot_y), "acMLAddFiles", "Action"),
            btn(
                "MLDel",
                in_bar(ML_DEL, foot_y),
                "acMLTableDeleteSelected",
                "Action",
            ),
            control_at(
                "SearchEdit",
                "MLSearch",
                in_bar(ML_SEARCH, foot_y),
                vec![font("Font")],
                None,
            ),
        ],
    );
    let list = |link: &str, name: &str, w: i32| {
        let place = Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,1,1")
            .attr("margins", "0,0,0,0")
            .attr("Size", format!("{w},160"));
        Element::new("control")
            .attr("link", link)
            .attr("name", name)
            .child(
                Element::new("properties")
                    .child(place)
                    .child(prop("Borders", ""))
                    .child(prop("GridLines", ""))
                    .child(prop("ParentBackground", "False"))
                    .child(color("BackgroundColor", ML_BG))
                    .child(color("RowColor1", ML_ROW1))
                    .child(color("RowColor2", ML_ROW2))
                    .child(font("Font"))
                    .child(font("ColumnHeaderFont"))
                    .child(font("AlphabeticIndexCellFont"))
                    .child(prop("TextureBackgroundHorz", "MLsbBg"))
                    .child(prop("TextureThumbHorz", "MLsbTh"))
                    .child(prop("ColumnHeaderFilterButton", "MLFilter")),
            )
    };
    let pane = |name: &str, align: &str, min: &str, control: Element| {
        let mut c = item(
            "LayoutContainer",
            name,
            vec![prop("Alignment", align), prop("SizeMinimal", min)],
        );
        c.children.push(Element::new("controls").child(control));
        c
    };
    let mut split = item(
        "LayoutSplitView",
        "MLContent",
        vec![
            prop("Alignment", "laClient"),
            prop("TextureSplitter", "MLSplit"),
        ],
    );
    split.children.push(
        Element::new("items")
            .child(pane(
                "MLTreePane",
                "laLeft",
                &format!("{ML_TREE_W},0"),
                list("MLGroupingTree", "MLTree", ML_TREE_W),
            ))
            .child(pane(
                "MLTablePane",
                "laClient",
                "0,0",
                list("MLTable", "MLTbl", 196),
            )),
    );
    let mut root = item(
        "LayoutContainer",
        "MusicLibraryFrame",
        vec![prop("Alignment", "laClient"), prop("Texture", "MLBg")],
    );
    root.children
        .push(Element::new("items").child(head).child(foot).child(split));
    let (w, h) = ML_SIZE;
    vec![
        Resource {
            kind: ResourceKind::Layout,
            name: "MusicLibraryFrame".into(),
            data: write_sxml(&layout(vec![root])).unwrap(),
        },
        image("MLBg", w, h, 1, |_, _, _| ML_BG),
        image("MLSplit", ML_SPLITTER as u32, 10, 1, |_, _, _| {
            ML_SPLIT_COLOR
        }),
        image("MLsbBg", 10, 6, 1, |_, _, _| px(70, 70, 70)),
        image("MLsbTh", 10, 6, 1, |_, _, _| px(160, 160, 160)),
        // N6: Filterknopf, Einzelbild 1 = wirksamer Filter
        image("MLFilter", 8, 8, 2, |k, _, _| {
            if k == 0 {
                ML_FILTER_OFF
            } else {
                ML_FILTER_ON
            }
        }),
    ]
}

/// [`skin_with_forms`] als ACS5-Datei.
pub fn acs5_forms() -> Vec<u8> {
    write_acs5(&skin_with_forms(), &[7u8; 16]).unwrap().data
}

/// N0 (BUG-082, M5-Bauart): wie [`acs5_forms`], das Formular `MusicLibraryFrame` zusätzlich
/// unten im Hauptfenster eingebettet (`LayoutDockSite` `laBottom`, [`ML_SIZE`]).
pub fn acs5_forms_embedded_ml() -> Vec<u8> {
    acs5_forms_embedded_ml_as("MusicLibraryFrame")
}

/// N7 (BUG-082, echtes M5): wie [`acs5_forms_embedded_ml`], das Bibliotheksformular heißt
/// aber `form` (M5: `ml`, im Schema mit `master="AIMPMainForm"`); ein Formular
/// `MusicLibraryFrame` gibt es dann nicht.
pub fn acs5_forms_embedded_ml_as(form: &str) -> Vec<u8> {
    let mut s = skin_with_forms();
    let (mw, mh) = ML_SIZE;
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "AIMPMainForm" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let site = item(
                "LayoutDockSite",
                "MLSite",
                vec![
                    prop("Alignment", "laBottom"),
                    prop("SizeMinimal", &format!("{mw},{mh}")),
                    Element::new("property")
                        .attr("name", "AllowedForms")
                        .attr("value", form)
                        .attr("default", form)
                        .child(Element::new("form").attr("name", form)),
                ],
            );
            let items = root
                .children
                .iter_mut()
                .find(|c| c.name == "items")
                .expect("items des Hauptformulars");
            items.children.push(site);
            r.data = write_sxml(&root).unwrap();
        }
        if r.kind == ResourceKind::Layout && r.name == "MusicLibraryFrame" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let mut tab_opts = Element::new("property").attr("name", "TabsOptions");
            tab_opts.children.push(prop("Skin", "PLTab"));
            assert!(add_control(
                &mut root,
                "MLHead",
                bound_at(
                    "TabControl",
                    "MLTabs",
                    ML_TABS,
                    vec![tab_opts],
                    ("prvMusicLibraryManager", "DataSources", "Action"),
                ),
            ));
            r.data = write_sxml(&root).unwrap();
            r.name = form.to_owned();
        }
        if r.kind == ResourceKind::Layout && r.name == "Schema" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let f = root
                .children
                .iter_mut()
                .filter(|c| c.name == "forms")
                .flat_map(|c| c.children.iter_mut())
                .find(|c| c.get_attr("name") == Some("MusicLibraryFrame"))
                .expect("Formular im Schema");
            if form != "MusicLibraryFrame" {
                f.attributes = vec![
                    ("name".into(), form.to_owned()),
                    ("master".into(), "AIMPMainForm".into()),
                ];
            }
            // BUG-125: eingebettet beim Start sichtbar (wie M5, ohne `InitialVisible`)
            for p in f.children.iter_mut().filter(|c| c.name == "properties") {
                p.children
                    .retain(|c| c.get_attr("name") != Some("InitialVisible"));
            }
            r.data = write_sxml(&root).unwrap();
        }
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// BUG-119: Suchfeld des Baums (`MLGroupingTree.QuickSearch`) in der Fußleiste der
/// Bibliothek in [`acs5_three_searches`].
pub const ML_TREE_SEARCH: (i32, i32, i32, i32) = (162, 182, 58, 16);
/// BUG-119: Suchfeld der Playlist (`Playlist.QuickSearch`) in der Fußleiste der Bibliothek.
pub const ML_PL_SEARCH: (i32, i32, i32, i32) = (222, 182, 58, 16);
/// BUG-119: Knopf zum Leeren der Tabellensuche (`MLSearch.Cancel`, sichtbar nach
/// `MLSearch.Text`).
pub const ML_SEARCH_CANCEL: (i32, i32, i32, i32) = (282, 182, 14, 16);

/// BUG-119 (`skin-library.md` §3e, M5-Bauart): wie [`acs5_forms_embedded_ml_as`]`("ml")`,
/// in der Fußleiste der Bibliothek drei Suchfelder: [`ML_SEARCH`] (Tabelle, ohne Bindung wie
/// ältere Skins), [`ML_TREE_SEARCH`] (`MLGroupingTree.QuickSearch`) und [`ML_PL_SEARCH`]
/// (`Playlist.QuickSearch`), dazu [`ML_SEARCH_CANCEL`] (`MLSearch.Cancel`, Sichtbarkeit
/// `MLSearch.Text`).
pub fn acs5_three_searches() -> Vec<u8> {
    let data = acs5_forms_embedded_ml_as("ml");
    let mut s = jam_skin_format::read_skin(&data).unwrap().skin;
    let foot_y = ML_SIZE.1 as i32 - 20;
    let in_bar = |r: (i32, i32, i32, i32)| (r.0, r.1 - foot_y, r.2, r.3);
    let font = || {
        Element::new("property")
            .attr("name", "Font")
            .child(prop("Name", "Tahoma"))
            .child(prop("Height", "-9"))
            .child(prop("Color", "-1"))
    };
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "ml" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let fields = [
                control_at(
                    "SearchEdit",
                    "MLTreeSearch",
                    in_bar(ML_TREE_SEARCH),
                    vec![font()],
                    Some(("MLGroupingTree", "QuickSearch")),
                ),
                control_at(
                    "SearchEdit",
                    "MLPlSearch",
                    in_bar(ML_PL_SEARCH),
                    vec![font()],
                    Some(("Playlist", "QuickSearch")),
                ),
            ];
            for f in fields {
                assert!(add_control(&mut root, "MLFoot", f));
            }
            let (cx, cy, cw, ch) = in_bar(ML_SEARCH_CANCEL);
            let cancel = Element::new("control")
                .attr("class", "Button")
                .attr("name", "MLSearchX")
                .child(
                    Element::new("properties")
                        .child(
                            Element::new("property")
                                .attr("name", "PlaceInfo")
                                .attr("anchors", "1,1,0,0")
                                .attr("margins", format!("{cx},{cy},0,0"))
                                .attr("Size", format!("{cw},{ch}")),
                        )
                        .child(prop("Skin", "Play"))
                        .child(prop("FramesPerState", "4"))
                        .child(
                            Element::new("property")
                                .attr("name", "Bindings")
                                .child(
                                    Element::new("link")
                                        .attr("Source", "MLSearch")
                                        .attr("SourcePin", "Cancel")
                                        .attr("TargetPin", "Action"),
                                )
                                .child(
                                    Element::new("link")
                                        .attr("Source", "MLSearch")
                                        .attr("SourcePin", "Text")
                                        .attr("TargetPin", "Visibility"),
                                ),
                        ),
                );
            assert!(add_control(&mut root, "MLFoot", cancel));
            r.data = write_sxml(&root).unwrap();
        }
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// BUG-086 (echtes M5): wie [`acs5_forms_embedded_ml_as`]`("ml")`, der Dock-Bereich der
/// Bibliothek steht aber vor dem der Playlist (`PlaylistFrame` mit `link="Playlist"`): `ml` ist
/// das erste eingebettete Formular.
pub fn acs5_ml_before_playlist() -> Vec<u8> {
    let data = acs5_forms_embedded_ml_as("ml");
    let mut s = jam_skin_format::read_skin(&data).unwrap().skin;
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "AIMPMainForm" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let items = root
                .children
                .iter_mut()
                .find(|c| c.name == "items")
                .expect("items des Hauptformulars");
            let ml = items
                .children
                .iter()
                .position(|c| c.get_attr("name") == Some("MLSite"))
                .expect("MLSite");
            let site = items.children.remove(ml);
            let pl = items
                .children
                .iter()
                .position(|c| c.get_attr("name") == Some("Site"))
                .expect("Dock-Bereich der Playlist");
            items.children.insert(pl, site);
            r.data = write_sxml(&root).unwrap();
        }
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// N10 (Antwort 536, echtes M5): Playlist und Bibliothek nebeneinander in einem
/// `LayoutSplitView` (`MLSplit`-Teiler): links der Dock-Bereich der Playlist (`laLeft`,
/// Formular `playlistframe` klein geschrieben wie in M5, Breite [`SPLIT_PL_W`]), rechts `ml`
/// (`laClient`). Abgedockt übernimmt `ml` den Platz.
pub fn acs5_ml_beside_playlist() -> Vec<u8> {
    acs5_m5_variant(M5Variant::Split)
}

/// N10: Breite des Dock-Bereichs der Playlist in [`acs5_ml_beside_playlist`].
pub const SPLIT_PL_W: i32 = 50;

/// BUG-095: Aufbauten, in denen die Playlist (`playlistframe`) neben der Bibliothek (`ml`)
/// liegt – wie M5 aufgebaut sein kann. Die Spalte der Playlist heißt `PLCol` (außer bei
/// [`M5Variant::Split`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M5Variant {
    /// `LayoutSplitView`: Dock-Bereich `laLeft`, `ml` `laClient` (N10)
    Split,
    /// Spalte `laLeft` mit fester Breite, Bild und Knopf, darin der Dock-Bereich; `ml` `laClient`
    FixedColumn,
    /// Spalte `laClient` mit Bild; `ml` `laRight` mit fester Breite
    FixedLibrary,
    /// Spalte `laLeft`, `ml` `laRight` mit fester Breite, kein `laClient`
    SideBoth,
    /// wie `FixedLibrary`, Sichtbarkeit der Spalte per Binding an `playlistframe.Docked`
    Bound,
    /// Spalte ist eine `LayoutTabbedGroup` (Bild) mit einer Seite, darin der Dock-Bereich
    Tabbed,
    /// Spalte `laLeft` und `ml` `laClient` mit Rändern (`AlignmentMargins`)
    Margins,
    /// `LayoutSplitView` aus Spalte `laLeft` (Bild, Knopf, darin der Dock-Bereich) und `ml`
    Split2,
    /// Echtes M5 (Antwort 539): `LayoutSplitView` (`laClient`) mit genau zwei Dock-Bereichen,
    /// beide `laClient` mit `ContentExtends` 13: erst `ml` (`SizeMinimal` 461,319), dann
    /// `playlistframe` (`SizeMinimal` 264,319, `AlignmentLevel` 1)
    Float,
}

impl M5Variant {
    pub const ALL: [M5Variant; 9] = [
        M5Variant::Split,
        M5Variant::FixedColumn,
        M5Variant::FixedLibrary,
        M5Variant::SideBoth,
        M5Variant::Bound,
        M5Variant::Tabbed,
        M5Variant::Margins,
        M5Variant::Split2,
        M5Variant::Float,
    ];
}

/// BUG-095: Muster [`M5Variant`] (auf Grundlage von [`acs5_forms_embedded_ml_as`]`("ml")`).
pub fn acs5_m5_variant(v: M5Variant) -> Vec<u8> {
    let data = acs5_forms_embedded_ml_as("ml");
    let mut s = jam_skin_format::read_skin(&data).unwrap().skin;
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "AIMPMainForm" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let items = root
                .children
                .iter_mut()
                .find(|c| c.name == "items")
                .expect("items des Hauptformulars");
            items
                .children
                .retain(|c| !matches!(c.get_attr("name"), Some("MLSite" | "Site")));
            let site = |name: &str, align: &str, min: &str, form: &str| {
                item(
                    "LayoutDockSite",
                    name,
                    vec![
                        prop("Alignment", align),
                        prop("SizeMinimal", min),
                        Element::new("property")
                            .attr("name", "AllowedForms")
                            .attr("value", form)
                            .attr("default", form)
                            .child(Element::new("form").attr("name", form)),
                    ],
                )
            };
            let with_items = |mut e: Element, list: Vec<Element>| {
                let mut it = Element::new("items");
                it.children = list;
                e.children.push(it);
                e
            };
            let pl_site = || site("Site", "laClient", "40,40", "playlistframe");
            let column = |class: &str, align: &str, extra: Vec<Element>, button: bool| {
                let mut props = vec![prop("Alignment", align)];
                props.extend(extra);
                let mut c = item(class, "PLCol", props);
                if button {
                    c.children.push(Element::new("controls").child(button_at(
                        "PLBtn",
                        (2, 2, 12, 12),
                        "acPlayerStop",
                    )));
                }
                c
            };
            let fixed_w = |w: i32| {
                vec![
                    prop("SizeMinimal", &format!("{w},40")),
                    prop("SizeMaximal", &format!("{w},4000")),
                ]
            };
            let ml_client = || site("MLSite", "laClient", "20,40", "ml");
            let ml_fixed = || {
                let mut e = site("MLSite", "laRight", "200,40", "ml");
                if let Some(p) = e.children.iter_mut().find(|c| c.name == "properties") {
                    p.children.push(prop("SizeMaximal", "200,4000"));
                }
                e
            };
            let added: Vec<Element> = match v {
                M5Variant::Split => {
                    let split = item(
                        "LayoutSplitView",
                        "Split",
                        vec![
                            prop("Alignment", "laClient"),
                            prop("TextureSplitter", "MLSplit"),
                        ],
                    );
                    vec![with_items(
                        split,
                        vec![
                            site(
                                "Site",
                                "laLeft",
                                &format!("{SPLIT_PL_W},40"),
                                "playlistframe",
                            ),
                            ml_client(),
                        ],
                    )]
                }
                M5Variant::FixedColumn => {
                    let mut extra = fixed_w(90);
                    extra.push(prop("Texture", "PL"));
                    vec![
                        with_items(
                            column("LayoutContainer", "laLeft", extra, true),
                            vec![pl_site()],
                        ),
                        ml_client(),
                    ]
                }
                M5Variant::FixedLibrary => vec![
                    ml_fixed(),
                    with_items(
                        column(
                            "LayoutContainer",
                            "laClient",
                            vec![prop("Texture", "PL")],
                            true,
                        ),
                        vec![pl_site()],
                    ),
                ],
                M5Variant::SideBoth => vec![
                    with_items(
                        column("LayoutContainer", "laLeft", fixed_w(90), false),
                        vec![pl_site()],
                    ),
                    ml_fixed(),
                ],
                M5Variant::Bound => {
                    let bind = Element::new("property").attr("name", "Bindings").child(
                        Element::new("link")
                            .attr("Source", "playlistframe")
                            .attr("SourcePin", "Docked")
                            .attr("TargetPin", "Visibility"),
                    );
                    vec![
                        ml_fixed(),
                        with_items(
                            column(
                                "LayoutContainer",
                                "laClient",
                                vec![prop("Texture", "PL"), bind],
                                false,
                            ),
                            vec![pl_site()],
                        ),
                    ]
                }
                M5Variant::Tabbed => {
                    let mut extra = fixed_w(90);
                    extra.push(prop("Texture", "PL"));
                    let page = item(
                        "LayoutContainer",
                        "PLPage",
                        vec![prop("Alignment", "laClient")],
                    );
                    vec![
                        with_items(
                            column("LayoutTabbedGroup", "laLeft", extra, false),
                            vec![with_items(page, vec![pl_site()])],
                        ),
                        ml_client(),
                    ]
                }
                M5Variant::Margins => {
                    let mut extra = fixed_w(90);
                    extra.push(prop("AlignmentMargins", "4,4,4,4"));
                    let mut ml = ml_client();
                    if let Some(p) = ml.children.iter_mut().find(|c| c.name == "properties") {
                        p.children.push(prop("AlignmentMargins", "2,2,2,2"));
                    }
                    vec![
                        with_items(
                            column("LayoutContainer", "laLeft", extra, false),
                            vec![pl_site()],
                        ),
                        ml,
                    ]
                }
                M5Variant::Float => Vec::new(),
                M5Variant::Split2 => {
                    let split = item(
                        "LayoutSplitView",
                        "Split",
                        vec![
                            prop("Alignment", "laClient"),
                            prop("TextureSplitter", "MLSplit"),
                        ],
                    );
                    let mut extra = vec![prop("SizeMinimal", "90,40")];
                    extra.push(prop("Texture", "PL"));
                    vec![with_items(
                        split,
                        vec![
                            with_items(
                                column("LayoutContainer", "laLeft", extra, true),
                                vec![pl_site()],
                            ),
                            ml_client(),
                        ],
                    )]
                }
            };
            let added = if v == M5Variant::Float {
                let ext = |mut e: Element, extra: &[(&str, &str)]| {
                    if let Some(p) = e.children.iter_mut().find(|c| c.name == "properties") {
                        p.children.push(prop("ContentExtends", "13,13,13,13"));
                        for (k, val) in extra {
                            p.children.push(prop(k, val));
                        }
                    }
                    e
                };
                let split = item(
                    "LayoutSplitView",
                    "Split",
                    vec![
                        prop("Alignment", "laClient"),
                        prop("TextureSplitter", "MLSplit"),
                    ],
                );
                vec![with_items(
                    split,
                    vec![
                        ext(site("MLSite", "laClient", "461,319", "ml"), &[]),
                        ext(
                            site("Site", "laClient", "264,319", "playlistframe"),
                            &[("AlignmentLevel", "1")],
                        ),
                    ],
                )]
            } else {
                added
            };
            items.children.extend(added);
            r.data = write_sxml(&root).unwrap();
        }
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// BUG-115: Größe des eigenen Fensters `opt` in [`acs5_skin_window`].
pub const SKINWIN_SIZE: (u32, u32) = (120, 80);
/// BUG-115: Grundfarbe des eigenen Fensters `opt`.
pub const SKINWIN_BG: [u8; 4] = px(140, 30, 160);
/// BUG-115: Schließen-Knopf (`opt.Visible`) im Fenster `opt`.
pub const SKINWIN_CLOSE: (i32, i32, i32, i32) = (100, 4, 16, 16);

/// BUG-117: Fläche des Symbols (Zeichen des privaten Bereichs, Schrift fehlt) im Fenster `opt`.
pub const SKINWIN_ICON: (i32, i32, i32, i32) = (4, 24, 40, 40);
/// BUG-117: schwarze Fläche mit `BlendingModeOpacity` = 10 (ohne `BlendingMode`, v0.28) im
/// Fenster `opt`.
pub const SKINWIN_FAINT: (i32, i32, i32, i32) = (60, 30, 30, 30);

/// BUG-115/116/117 (`skin-data-providers.md` „Eigene Formulare des Skins als Fenster“ v0.8,
/// `skin-text.md` v0.25): wie [`acs5_forms`], dazu das eigene Formular `opt`
/// (`master="AIMPMainForm"`, eigene Layoutdatei, „Skin Settings“ im Fenstermenü, ohne
/// `InitialVisible`) mit Schließen-Knopf [`SKINWIN_CLOSE`]. Seine Größe [`SKINWIN_SIZE`] kommt
/// nur aus der Textur [`SKINWIN_BG`]; ein `LayoutScrollView` darin (`LayoutContainer31` ›
/// Ansicht) hat drei Blöcke von je [`SKINWIN_BLOCK_H`] mit Radioknöpfen ([`SKINWIN_RADIOS`],
/// BUG-118), deren Höhe nicht mitzählt. Dazu ein `TextDisplay` mit einem Zeichen des privaten
/// Bereichs in einer fehlenden Symbolschrift ([`SKINWIN_ICON`]), eine schwarze Fläche mit
/// Deckkraft 10 ([`SKINWIN_FAINT`]), Marken für `ThemeController.Position` 1/2
/// ([`SKINWIN_MARKS`]) und der Farbschema-Knopf [`SKINWIN_THEME`].
pub fn acs5_skin_window() -> Vec<u8> {
    let mut s = skin_with_forms();
    let (w, h) = SKINWIN_SIZE;
    let (fx, fy, fw, fh) = SKINWIN_FAINT;
    // BUG-118 (wie M5): `LayoutContainer31` › `LayoutScrollView` › drei Blöcke
    // (`LayoutContainer17` …, `laTop` 0,60) › `Panel` › Radioknopf und Beschriftung
    let mut view = item(
        "LayoutScrollView",
        "OptScroll",
        vec![prop("Alignment", "laClient")],
    );
    let mut blocks = Element::new("items");
    for (name, v) in SKINWIN_RADIOS {
        blocks.children.push(radio_block(name, v));
    }
    view.children.push(blocks);
    let mut c31 = item(
        "LayoutContainer",
        "LayoutContainer31",
        vec![prop("Alignment", "laClient")],
    );
    c31.children.push(Element::new("items").child(view));
    let mut opt = simple_form_items(
        "opt",
        "OptBg",
        vec![
            bound_at(
                "Button",
                "OptClose",
                SKINWIN_CLOSE,
                vec![prop("Skin", "Play"), prop("FramesPerState", "4")],
                ("opt", "Visible", "Action"),
            ),
            bound_at(
                "TextDisplay",
                "OptIcon",
                SKINWIN_ICON,
                vec![
                    prop("Template", "\u{E700}"),
                    Element::new("property")
                        .attr("name", "Font")
                        .child(prop("Name", "FluentSystemIcons-Filled"))
                        .child(prop("Height", "-36"))
                        .child(prop("Color", "-16777216")),
                ],
                ("opt", "Visible", "Visibility"),
            ),
            Element::new("control")
                .attr("class", "Panel")
                .attr("name", "OptFaint")
                .child(
                    Element::new("properties")
                        .child(
                            Element::new("property")
                                .attr("name", "PlaceInfo")
                                .attr("anchors", "1,1,0,0")
                                .attr("margins", format!("{fx},{fy},0,0"))
                                .attr("Size", format!("{fw},{fh}")),
                        )
                        .child(
                            Element::new("property")
                                .attr("name", "Color")
                                .child(prop("Value", "4278190080")),
                        )
                        .child(prop("BlendingModeOpacity", "10")),
                ),
            mark_panel("OptMark1", SKINWIN_MARKS[0], "Value = 1"),
            mark_panel("OptMark2", SKINWIN_MARKS[1], "Value = 2"),
            bound_at(
                "Button",
                "OptTheme",
                SKINWIN_THEME,
                vec![prop("Skin", "Play"), prop("FramesPerState", "4")],
                ("ThemeSwitcherMenu", "ContextMenu", "ContextMenu"),
            ),
        ],
        vec![c31],
    );
    s.resources.push(opt.remove(0));
    s.resources
        .push(image("OptBg", w, h, 1, |_, _, _| SKINWIN_BG));
    let (lw, lh) = (50u32, SKINWIN_BLOCK_H as u32);
    let b = SKINWIN_LINE as u32;
    s.resources
        .push(image("OptLine", lw, lh, 1, move |_, x, y| {
            if x < b || y < b || x >= lw - b || y >= lh - b {
                SKINWIN_LINE_COLOR
            } else {
                [0; 4]
            }
        }));
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "Schema" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let forms = root
                .children
                .iter_mut()
                .find(|c| c.name == "forms")
                .expect("forms im Schema");
            forms.children.push(
                Element::new("form")
                    .attr("name", "opt")
                    .attr("master", "AIMPMainForm")
                    .child(
                        Element::new("properties")
                            .child(prop("DisplayName", "Skin Settings"))
                            .child(prop("RegisterInMenu", "True")),
                    ),
            );
            root.children.push(theme_providers());
            r.data = write_sxml(&root).unwrap();
        }
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// BUG-118: Radioknöpfe im ScrollView von `opt`: Block (Name, Wert an
/// `ThemeController.Position`), je 60 hoch untereinander.
pub const SKINWIN_RADIOS: [(&str, i64); 3] = [
    ("LayoutContainer17", 1),
    ("LayoutContainer33", 0),
    ("LayoutContainer28", 2),
];
/// BUG-118: Radioknopf eines Blocks (relativ zum Block; `anchors` 0,0,1,1 wie M5).
pub const SKINWIN_RADIO: (i32, i32, i32, i32) = (17, 4, 26, 26);
/// BUG-118: Breite des Rahmens „…line“ über jedem Block (deckend; innen durchsichtig).
pub const SKINWIN_LINE: i32 = 6;
/// BUG-118: Farbe des Rahmens.
pub const SKINWIN_LINE_COLOR: [u8; 4] = px(200, 200, 200);
/// BUG-118: Höhe eines Blocks.
pub const SKINWIN_BLOCK_H: i32 = 60;
/// BUG-118: Marke für `ThemeController.Position` = 1 bzw. 2 im Fenster `opt`.
pub const SKINWIN_MARKS: [(i32, i32, i32, i32); 2] = [(60, 66, 10, 10), (74, 66, 10, 10)];
/// BUG-118: Farben der Marken.
pub const SKINWIN_MARK_COLORS: [[u8; 4]; 2] = [px(230, 40, 40), px(40, 230, 40)];
/// BUG-118: Farbschema-Knopf (`ThemeSwitcherMenu.ContextMenu`) im Fenster `opt`.
pub const SKINWIN_THEME: (i32, i32, i32, i32) = (80, 4, 16, 16);

/// BUG-118: Block `name` (`laTop`, [`SKINWIN_BLOCK_H`] hoch) mit `Panel` (50 breit) ›
/// Radioknopf [`SKINWIN_RADIO`] (`Accessibility` `Value <> v`, `Action` `v`, `State`
/// `Value = v` an `ThemeController.Position`) und Beschriftung (`Button` mit `Caption`, nur
/// `Accessibility`), ohne Überlappung.
fn radio_block(name: &str, v: i64) -> Element {
    let (rx, ry, rw, rh) = SKINWIN_RADIO;
    let (pw, ph) = (50, SKINWIN_BLOCK_H);
    let bind = |pin: &str, expr: String| {
        Element::new("link")
            .attr("Source", "ThemeController")
            .attr("SourcePin", "Position")
            .attr("TargetPin", pin)
            .attr("Expression", expr)
    };
    let place = |anchors: &str, margins: String, size: String| {
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", anchors)
            .attr("margins", margins)
            .attr("Size", size)
    };
    let mut radio_bind = Element::new("property").attr("name", "Bindings");
    radio_bind.children = vec![
        bind("Accessibility", format!("Value <> {v}")),
        bind("Action", v.to_string()),
        bind("State", format!("Value = {v}")),
    ];
    let radio = Element::new("control")
        .attr("class", "Button")
        .attr("name", format!("{name}Radio"))
        .child(
            Element::new("properties")
                .child(place(
                    "0,0,1,1",
                    format!("{rx},{ry},{},{}", pw - rx - rw, ph - ry - rh),
                    format!("{rw},{rh}"),
                ))
                .child(prop("Skin", "Play"))
                .child(prop("FramesPerState", "4"))
                .child(radio_bind),
        );
    let mut label_bind = Element::new("property").attr("name", "Bindings");
    label_bind.children = vec![bind("Accessibility", format!("Value <> {v}"))];
    let label = Element::new("control")
        .attr("class", "Button")
        .attr("name", format!("{name}Label"))
        .child(
            Element::new("properties")
                .child(place("1,1,0,0", "2,36,0,0".into(), "40,16".into()))
                .child(prop("Caption", name))
                .child(label_bind),
        );
    let panel = Element::new("control")
        .attr("class", "Panel")
        .attr("name", format!("{name}Panel"))
        .child(Element::new("properties").child(place(
            "1,1,0,0",
            "0,0,0,0".into(),
            format!("{pw},{ph}"),
        )))
        .child(Element::new("controls").child(radio).child(label));
    let mut block = item(
        "LayoutContainer",
        name,
        vec![
            prop("Alignment", "laTop"),
            prop("SizeMinimal", &format!("0,{ph}")),
        ],
    );
    // BUG-118 (wie M5 „…line“): späteres, gleich großes Geschwister-Panel mit Rahmenbild
    // (innen durchsichtig), `HitTestMode="2" HitTestMask="0"`
    let line = Element::new("control")
        .attr("class", "Panel")
        .attr("name", format!("{name}line"))
        .child(
            Element::new("properties")
                .child(place("1,1,0,0", "0,0,0,0".into(), format!("{pw},{ph}")))
                .child(
                    Element::new("property")
                        .attr("name", "Skin")
                        .attr("value", "OptLine")
                        .attr("HitTestMask", "0")
                        .attr("HitTestMode", "2"),
                ),
        );
    block
        .children
        .push(Element::new("controls").child(panel).child(line));
    block
}

/// BUG-118: Marke `name` bei `r`, sichtbar nach `ThemeController.Position` (`expr`).
fn mark_panel(name: &str, r: (i32, i32, i32, i32), expr: &str) -> Element {
    let k = if name.ends_with('1') { 0 } else { 1 };
    let c = SKINWIN_MARK_COLORS[k];
    let argb = 0xFF00_0000u32 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]);
    let (x, y, w, h) = r;
    Element::new("control")
        .attr("class", "Panel")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", format!("{x},{y},0,0"))
                        .attr("Size", format!("{w},{h}")),
                )
                .child(
                    Element::new("property")
                        .attr("name", "Color")
                        .child(prop("Value", &argb.to_string())),
                )
                .child(
                    Element::new("property").attr("name", "Bindings").child(
                        Element::new("link")
                            .attr("Source", "ThemeController")
                            .attr("SourcePin", "Position")
                            .attr("TargetPin", "Visibility")
                            .attr("Expression", expr),
                    ),
                ),
        )
}

/// BUG-118: Provider `ThemeController` – wie vermutlich in M5 ein `ScriptableOperatorCounter`
/// (`Module` 3) mit Binding auf `Position` (Quelle `ThemeSource`, `LogicalOperatorCounter`;
/// Rückfrage 553) – und `ThemeSwitcherMenu` (`CustomContextMenu`: „Light“ = 1, „Dark“ = 2).
fn theme_providers() -> Element {
    let item_of = |name: &str, caption: &str, v: i64| {
        let mut b = Element::new("property").attr("name", "Bindings");
        b.children = vec![
            Element::new("link")
                .attr("Source", "ThemeController")
                .attr("SourcePin", "Position")
                .attr("TargetPin", "Action")
                .attr("Expression", v.to_string()),
            Element::new("link")
                .attr("Source", "ThemeController")
                .attr("SourcePin", "Position")
                .attr("TargetPin", "State")
                .attr("Expression", format!("Value = {v}")),
        ];
        Element::new("item").attr("name", name).child(
            Element::new("properties")
                .child(prop("Caption", caption))
                .child(prop("RadioItem", "True"))
                .child(prop("RadioGroupIndex", "0"))
                .child(b),
        )
    };
    let mut items = Element::new("items");
    items.children = vec![
        item_of("ItemLight", "Light", 1),
        item_of("ItemDark", "Dark", 2),
    ];
    Element::new("providers")
        .child(
            Element::new("provider")
                .attr("name", "ThemeSource")
                .attr("class", "LogicalOperatorCounter")
                .child(Element::new("properties").child(prop("Module", "3"))),
        )
        .child(
            Element::new("provider")
                .attr("name", "ThemeController")
                .attr("class", "ScriptableOperatorCounter")
                .child(
                    Element::new("properties").child(prop("Module", "3")).child(
                        Element::new("property").attr("name", "Bindings").child(
                            Element::new("link")
                                .attr("Source", "ThemeSource")
                                .attr("SourcePin", "Position")
                                .attr("TargetPin", "Position"),
                        ),
                    ),
                ),
        )
        .child(
            Element::new("provider")
                .attr("name", "ThemeSwitcherMenu")
                .attr("class", "CustomContextMenu")
                .child(Element::new("properties"))
                .child(items),
        )
}

/// BUG-122: Größe des Inhalts von `VisualizationFrame` (wie M5 `VisualDisplay` 260 × 260) in
/// [`acs5_skin_forms_more`]; dazu ringsum 13 Pixel Rand.
pub const VISFRAME_CONTENT: (u32, u32) = (260, 260);

/// BUG-121/122 (`skin-data-providers.md` v0.9/v0.10): wie [`acs5_skin_window`], dazu weitere
/// Formulare mit eigener Layoutdatei:
/// - `DropWheel` (`master` Hauptfenster; festes Formular, nie als eigenes Fenster),
/// - `NoMaster` (ohne `master`; nie),
/// - `LyricsTRY` (`master="TrayControl"`; nur bei sichtbarer Tray-Steuerung, nicht beim Start),
/// - `VisualizationFrame` (`master` Hauptfenster, `InitialVisible` False, `RegisterInMenu`
///   False, Rand 13 um einen Inhalt [`VISFRAME_CONTENT`]); das Cover des Hauptfensters
///   (`MainCover`) schaltet es per Rechtsklick (`VisualizationFrame.Visible` → `ContextMenu`),
/// - `EQ1` (`master` Hauptfenster, `DisplayName` `@Lng:16;`, `RegisterInMenu` True,
///   `InitialVisible` False): ersetzt den Equalizer-Eintrag des Hauptmenüs.
pub fn acs5_skin_forms_more() -> Vec<u8> {
    let data = acs5_skin_window();
    let mut s = jam_skin_format::read_skin(&data).unwrap().skin;
    let (vw, vh) = VISFRAME_CONTENT;
    let plain = |name: &str, color: [u8; 4]| {
        let bg = format!("{name}Bg");
        let r = simple_form(name, &bg, vec![]);
        (r, image(&bg, 40, 30, 1, move |_, _, _| color))
    };
    for (name, color) in [
        ("DropWheel", px(10, 10, 10)),
        ("NoMaster", px(20, 20, 20)),
        ("LyricsTRY", px(30, 30, 30)),
        ("EQ1", px(40, 40, 40)),
    ] {
        let (r, img) = plain(name, color);
        s.resources.push(r);
        s.resources.push(img);
    }
    // VisualizationFrame: laClient mit Rand 13, darin der Inhalt mit SizeMinimal 260,260
    let mut outer = item(
        "LayoutContainer",
        "VisClient",
        vec![
            prop("Alignment", "laClient"),
            prop("AlignmentMargins", "13,13,13,13"),
        ],
    );
    outer.children.push(Element::new("items").child(item(
        "LayoutContainer",
        "VisualDisplay1",
        vec![
            prop("Alignment", "laClient"),
            prop("SizeMinimal", &format!("{vw},{vh}")),
        ],
    )));
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "VisualizationFrame".into(),
        data: write_sxml(&layout(vec![outer])).unwrap(),
    });
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "Schema" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            let forms = root
                .children
                .iter_mut()
                .find(|c| c.name == "forms")
                .expect("forms im Schema");
            let form = |name: &str, master: Option<&str>, props: Vec<Element>| {
                let mut f = Element::new("form").attr("name", name);
                if let Some(m) = master {
                    f = f.attr("master", m);
                }
                let mut p = Element::new("properties");
                p.children = props;
                f.child(p)
            };
            forms.children.extend([
                form("DropWheel", Some("AIMPMainForm"), vec![]),
                form("NoMaster", None, vec![]),
                form("LyricsTRY", Some("TrayControl"), vec![]),
                form(
                    "VisualizationFrame",
                    Some("AIMPMainForm"),
                    vec![
                        prop("InitialVisible", "False"),
                        prop("RegisterInMenu", "False"),
                    ],
                ),
                form(
                    "EQ1",
                    Some("AIMPMainForm"),
                    vec![
                        prop("DisplayName", "@Lng:16;"),
                        prop("RegisterInMenu", "True"),
                        prop("InitialVisible", "False"),
                    ],
                ),
            ]);
            r.data = write_sxml(&root).unwrap();
        }
        if r.kind == ResourceKind::Layout && r.name == "AIMPMainForm" {
            let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
            let mut root = doc.roots.remove(0);
            assert!(add_binding(
                &mut root,
                "MainCover",
                Element::new("link")
                    .attr("Source", "VisualizationFrame")
                    .attr("SourcePin", "Visible")
                    .attr("TargetPin", "ContextMenu"),
            ));
            r.data = write_sxml(&root).unwrap();
        }
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// BUG-135 (Charm „old skin“): [`skin`] mit einem Verweis `OldSkin` (`TextDisplayEx`,
/// `[url=]old skin[/url]`, `HitTestByText` False, `OnHyperlinkClick` =
/// `ThemeBackToOldSkinHelper`) über die ganze Breite oben; der Handler ruft
/// `ApplySkin(target)` wie Charm `ApplySkin('Bliss 4K')`.
pub fn acs5_old_skin_link(target: &str) -> Vec<u8> {
    let mut s = skin();
    let script = format!(
        "procedure Execute(Sender, Arguments: TComponent);\nbegin\n  ApplySkin('{target}');\nend;"
    );
    s.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "sBackToOldSkin".into(),
        data: jam_skin_format::script::write_fsxml(
            &jam_skin_format::script::source::compile(&script).unwrap(),
        )
        .unwrap(),
    });
    for r in &mut s.resources {
        if r.kind != ResourceKind::Layout {
            continue;
        }
        let mut doc = jam_skin_format::xml::read_sxml(&r.data).unwrap();
        let mut root = doc.roots.remove(0);
        if r.name == "Schema" {
            let helper = Element::new("provider")
                .attr("name", "ThemeBackToOldSkinHelper")
                .attr("class", "ScriptableEventHandler")
                .child(Element::new("properties").child(prop("Script", "sBackToOldSkin")));
            match root.children.iter_mut().find(|c| c.name == "providers") {
                Some(p) => p.children.push(helper),
                None => root.children.push(Element::new("providers").child(helper)),
            }
        } else if r.name == "AIMPMainForm" {
            let link = Element::new("control")
                .attr("class", "TextDisplayEx")
                .attr("name", "OldSkin")
                .child(
                    Element::new("properties")
                        .child(
                            Element::new("property")
                                .attr("name", "PlaceInfo")
                                .attr("anchors", "1,1,1,0")
                                .attr("margins", "0,0,0,0")
                                .attr("Size", "100,12"),
                        )
                        .child(prop("Template", "Back to the [url=]old skin[/url]."))
                        .child(prop("HitTestByText", "False"))
                        .child(prop("OnHyperlinkClick", "ThemeBackToOldSkinHelper"))
                        .child(prop("ZOrder", "1000")),
                );
            match root.children.iter_mut().find(|c| c.name == "controls") {
                Some(c) => c.children.push(link),
                None => root.children.push(Element::new("controls").child(link)),
            }
        } else {
            continue;
        }
        r.data = write_sxml(&root).unwrap();
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// Verknüpfung `link` an die `Bindings` des Steuerelements `name` anhängen; `true`, wenn es
/// gefunden wurde.
fn add_binding(e: &mut Element, name: &str, link: Element) -> bool {
    if e.name == "control" && e.get_attr("name") == Some(name) {
        let props = match e.children.iter_mut().find(|c| c.name == "properties") {
            Some(p) => p,
            None => {
                e.children.push(Element::new("properties"));
                e.children.last_mut().unwrap()
            }
        };
        match props
            .children
            .iter_mut()
            .find(|c| c.get_attr("name") == Some("Bindings"))
        {
            Some(b) => b.children.push(link),
            None => props.children.push(
                Element::new("property")
                    .attr("name", "Bindings")
                    .child(link),
            ),
        }
        return true;
    }
    e.children
        .iter_mut()
        .any(|c| add_binding(c, name, link.clone()))
}

/// [`skin_with_forms_qfi`] mit `prvPlayingFileInfo` als ACS5-Datei (R2c).
pub fn acs5_forms_qfi_playing() -> Vec<u8> {
    write_acs5(&skin_with_forms_qfi("prvPlayingFileInfo"), &[7u8; 16])
        .unwrap()
        .data
}

/// [`skin_with_playlist`] als ACS5-Datei.
pub fn acs5_playlist() -> Vec<u8> {
    write_acs5(&skin_with_playlist(), &[7u8; 16]).unwrap().data
}

/// Wie [`skin`], der obere Container mit `SizeMaximal` (z. B. `"400,0"`: nur die Breite
/// begrenzt, wie einige Skins; BUG-010).
pub fn skin_with_top_max(max: Option<&str>) -> Skin {
    skin_variant(max, None)
}

/// Wie [`skin`], mit `AllowResizeBy<attr> = False` am Wurzelcontainer (`"Width"`: Breite
/// fest, Höhe frei, wie Fantasy; BUG-010).
pub fn skin_fixed(attr: &str) -> Skin {
    skin_variant(None, Some(attr))
}

fn skin_variant(max: Option<&str>, fixed: Option<&str>) -> Skin {
    skin_variant_eq(max, fixed, false, false)
}

/// U6: Höhe des oberen Teils von [`skin_window`] (Dock-Bereich darunter).
pub const WINDOW_TOP: i32 = 50;
/// U6: Anfangsgröße von [`skin_window`] (oben 50, Playlist 60).
pub const WINDOW_SIZE: (u32, u32) = (120, 110);

/// U6: Wie [`skin`], mit `AllowResizeByWidth = False` (Höhe frei), Dock-Bereich ohne
/// Mindesthöhe und einer 60 px hohen eingebetteten Playlist (`PL` 120×60, blau, freie Fläche
/// zum Ablösen). Abgelöst ist das Hauptfenster 120×50.
pub fn skin_window() -> Skin {
    skin_variant_eq(None, Some("Width"), false, true)
}

/// [`skin_window`] als ACS5-Datei.
pub fn acs5_window() -> Vec<u8> {
    write_acs5(&skin_window(), &[7u8; 16]).unwrap().data
}

fn skin_variant_eq(max: Option<&str>, fixed: Option<&str>, eq: bool, u6: bool) -> Skin {
    let mut top_props = vec![prop("Alignment", "laTop"), prop("Texture", "Top")];
    if let Some(m) = max {
        top_props.push(prop("SizeMaximal", m));
    }
    let mut top = item("LayoutContainer", "Top", top_props);
    top.children.push(
        Element::new("controls")
            .child(button("Play", 30, "acPlayerPlayPause"))
            .child(button("Exit", 60, "acMainExit"))
            .child(button("Opt", 90, "acQueueManager"))
            .child(button_at("Stop", (30, 34, 20, 14), "acPlayerStop"))
            .child(button_at("Next", (90, 34, 20, 14), "acPlayerNextTrack"))
            .child(menu_button("MenuBtn", (60, 34, 20, 14), "pmMainMenu"))
            .child(spectrum()),
    );
    if eq {
        if let Some(c) = top.children.last_mut() {
            c.children.push(control_at(
                "Button",
                "EqBtn",
                EQ_BUTTON,
                vec![prop("Skin", "Play"), prop("FramesPerState", "4")],
                Some(("EqualizerFrame", "Visible")),
            ));
        }
    }
    let site = item(
        "LayoutDockSite",
        "Site",
        vec![
            prop("Alignment", "laClient"),
            // BUG-125: das `SizeMinimal` des Dock-Bereichs zählt jetzt zur Mindestgröße; 120,8
            // (Höhe der Playlist `PL`) hält die bisherige Anfangsgröße [`SIZE`] (vorher 120,40,
            // das nicht mitzählte)
            prop("SizeMinimal", if u6 { "120,0" } else { "120,8" }),
            Element::new("property")
                .attr("name", "AllowedForms")
                .attr("value", "PlaylistFrame")
                .attr("default", "PlaylistFrame")
                .child(Element::new("form").attr("name", "PlaylistFrame")),
        ],
    );
    let mut main = layout(vec![top, site]);
    if let Some(a) = fixed {
        main = main.attr(format!("AllowResizeBy{a}"), "False");
    }
    let playlist = layout(vec![item(
        "LayoutContainer",
        "PL",
        vec![prop("Alignment", "laClient"), prop("Texture", "PL")],
    )]);
    let mut forms = Element::new("forms")
        .child(Element::new("form").attr("name", "AIMPMainForm"))
        .child(Element::new("form").attr("name", "PlaylistFrame"));
    if eq {
        // BUG-143: ohne `InitialVisible` wäre es beim ersten Start offen; die U5-Tests öffnen
        // es per Knopf
        forms = forms.child(
            Element::new("form")
                .attr("name", "EqualizerFrame")
                .child(Element::new("properties").child(prop("InitialVisible", "False"))),
        );
    }
    let schema = Element::new("skin")
        .child(Element::new("properties").child(menu_group()))
        .child(forms);
    let mut s = Skin::new(None);
    // Oben: grau, Ecke oben links durchsichtig, daneben halbdurchsichtig (vormultipliziert).
    s.resources
        .push(image("Top", 120, 50, 1, |_, x, y| match (x, y) {
            (0..10, 0..10) => [0; 4],
            (10..20, 0..10) => [0, 0, 100, 128],
            _ => px(128, 128, 128),
        }));
    s.resources
        .push(image("Play", 20, 20, 4, |k, _, _| PLAY_LOOK[k as usize]));
    s.resources.push(if u6 {
        image("PL", 120, 60, 1, |_, _, _| px(0, 0, 255))
    } else {
        image("PL", 8, 8, 1, |_, _, _| px(0, 0, 255))
    });
    s.resources.extend(menu_images());
    for (name, d) in [
        ("Schema", schema),
        ("AIMPMainForm", main),
        ("PlaylistFrame", playlist),
    ] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s
}

/// V2b: wie [`skin`], aber mit anderer Gruppe `menu`: `Texture` Einzelbilder 0/1 in `tex`
/// und Schriftfarben `fonts` (`Font`, `FontDisabled`, `FontSelected`; ARGB).
pub fn skin_menu(tex: [[u8; 4]; 2], fonts: [u32; 3]) -> Skin {
    let mut s = skin();
    for r in &mut s.resources {
        if r.name == "MenuTex" {
            *r = image("MenuTex", 75, 20, 2, |k, _, _| tex[k as usize]);
        }
        if r.name == "Schema" {
            let schema = Element::new("skin")
                .child(Element::new("properties").child(menu_group_with(fonts)))
                .child(
                    Element::new("forms")
                        .child(Element::new("form").attr("name", "AIMPMainForm"))
                        .child(Element::new("form").attr("name", "PlaylistFrame")),
                );
            r.data = write_sxml(&schema).unwrap();
        }
    }
    s
}

/// [`skin_menu`] als ACS5-Datei.
pub fn acs5_menu(tex: [[u8; 4]; 2], fonts: [u32; 3]) -> Vec<u8> {
    write_acs5(&skin_menu(tex, fonts), &[7u8; 16]).unwrap().data
}

/// Der Test-Skin als ACS5-Datei.
pub fn acs5() -> Vec<u8> {
    write_acs5(&skin(), &[7u8; 16]).unwrap().data
}

/// [`skin_fixed`] als ACS5-Datei.
pub fn acs5_fixed(attr: &str) -> Vec<u8> {
    write_acs5(&skin_fixed(attr), &[7u8; 16]).unwrap().data
}

/// [`skin_with_top_max`] als ACS5-Datei.
pub fn acs5_with_top_max(max: &str) -> Vec<u8> {
    write_acs5(&skin_with_top_max(Some(max)), &[7u8; 16])
        .unwrap()
        .data
}

/// H3: Eigenschaften, deren Wert (Liste ganzer Zahlen) beim Hochskalieren mit `k` malgenommen
/// wird.
const SCALED_PROPS: [&str; 10] = [
    "SizeMinimal",
    "SizeMaximal",
    "Height",
    "InitialSize",
    "Borders",
    "ContentOffsets",
    "AlignmentMargins",
    "TextOffsets",
    "Padding",
    "Spacing",
];

fn scale_list(v: &str, k: i64) -> String {
    v.split(',')
        .map(|p| match p.trim().parse::<i64>() {
            Ok(n) => (n * k).to_string(),
            Err(_) => p.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn scale_element(e: &mut Element, k: i64) {
    if e.name == "property" {
        let name = e.get_attr("name").unwrap_or_default().to_owned();
        for (a, v) in e.attributes.iter_mut() {
            let scale = match a.as_str() {
                "margins" | "Size" => name == "PlaceInfo",
                "value" => SCALED_PROPS.contains(&name.as_str()),
                _ => false,
            };
            if scale {
                *v = scale_list(v, k);
            }
        }
    }
    for c in &mut e.children {
        scale_element(c, k);
    }
}

/// Bild mit Faktor `k` vergrößern (nächster Nachbar; die Einzelbilder bleiben gleich groß
/// zueinander), Ränder mitskaliert.
fn scale_image(data: &[u8], k: u32) -> Option<Vec<u8>> {
    let mut img = jam_skin_format::image::read_image(data).ok()?;
    let p = img.pixels.as_mut()?;
    let (w, h) = (p.width, p.height);
    let mut out = Vec::with_capacity((w * h * k * k * 4) as usize);
    for y in 0..h * k {
        let row = &p.data[((y / k) * w * 4) as usize..((y / k + 1) * w * 4) as usize];
        for x in 0..w * k {
            let i = ((x / k) * 4) as usize;
            out.extend_from_slice(&row[i..i + 4]);
        }
    }
    p.width = w * k;
    p.height = h * k;
    p.data = out;
    let ki = k as i32;
    if let Some(l) = img.layout.as_mut() {
        let m = &mut l.margins;
        (m.left, m.top, m.right, m.bottom) = (m.left * k, m.top * k, m.right * k, m.bottom * k);
        let c = &mut l.content_offsets;
        (c.left, c.top, c.right, c.bottom) = (c.left * ki, c.top * ki, c.right * ki, c.bottom * ki);
        for t in &mut l.tile_areas {
            t.position *= ki;
            t.length *= ki;
        }
    }
    img.source = ImageFormat::Aclimg32;
    img.fram = None;
    img.ifam = None;
    img.xdpi = Some((96 * k).min(u32::from(u16::MAX)) as u16);
    write_aclimg32(&img).ok()
}

/// H3 Fall A: [`skin_with_forms`] mit Faktor `k` hochskaliert (Bilder, Lagen, Größen,
/// Schrifthöhen; „2×/4× DPI“) und mit `textures` zusätzlichen großen Hintergründen
/// (je 480·k × 270·k, verlaufend gefärbt) in verborgenen Containern des Hauptfensters – wie
/// Skins mit vielen großen Texturen für Zustände, die nur zeitweise zu sehen sind.
pub fn skin_scaled(k: u32, textures: u32) -> Skin {
    let mut s = skin_with_forms();
    let ki = i64::from(k);
    for r in &mut s.resources {
        match r.kind {
            ResourceKind::Image => {
                if let Some(d) = scale_image(&r.data, k) {
                    r.data = d;
                }
            }
            ResourceKind::Layout => {
                let Ok((_, doc)) = jam_skin_format::xml::read_any(&r.data) else {
                    continue;
                };
                let Ok(mut root) = doc.into_single_root() else {
                    continue;
                };
                scale_element(&mut root, ki);
                if r.name == "AIMPMainForm" {
                    if let Some(items) = root.children.iter_mut().find(|c| c.name == "items") {
                        for t in 0..textures {
                            items.children.push(item(
                                "LayoutContainer",
                                &format!("Big{t}"),
                                vec![
                                    prop("Alignment", "laClient"),
                                    prop("Texture", &format!("BigTex{t}")),
                                    prop("Visible", "0"),
                                ],
                            ));
                        }
                    }
                }
                if let Ok(d) = write_sxml(&root) {
                    r.data = d;
                }
            }
            _ => {}
        }
    }
    for t in 0..textures {
        let (w, h) = (480 * k, 270 * k);
        s.resources
            .push(image(&format!("BigTex{t}"), w, h, 1, |_, x, y| {
                px(
                    (x * 255 / w) as u8,
                    (y * 255 / h) as u8,
                    (t * 40 % 256) as u8,
                )
            }));
    }
    s
}

/// [`skin_scaled`] als ACS5-Datei.
pub fn acs5_scaled(k: u32, textures: u32) -> Vec<u8> {
    write_acs5(&skin_scaled(k, textures), &[7u8; 16])
        .unwrap()
        .data
}

/// H5b: ACS4-Testskin mit vielen Bildern (Muster großer ACS4-Skins: tausende Einträge, Bilder
/// als `.img` mit ACLIMG32, Layouts als `.xml` mit BXML, eine zlib-Kompression über alles).
/// Grundlage ist [`skin_with_forms`]; dazu `images` Bilder (16…143 px, 1–4 Einzelbilder) und
/// `big` große Bilder (1200×800), jedes von einem verborgenen Container in `AIMPMainForm`
/// über `Texture` mit Endung (`Img7.img`) verwendet; außerdem 40 Skripte (`.script`, je 50
/// Funktionen) und 6 Sprachdateien (`.lng`, je 500 Einträge).
pub fn acs4_many(images: u32, big: u32) -> Vec<u8> {
    acs4_build(images, big, 40, 0)
}

/// H5c: ACS4-Testskin nach dem Muster von WMP11/WMP12BetaX (Antwort 450): viele kleine
/// Bilder, nur 3 Skripte und sehr große Layouts – jedes Formular erhält `groups` Gruppen aus
/// [`heavy_group`] (je Gruppe ein Container mit 10 Steuerelementen, Bindings mit Ausdrücken
/// und eine Sichtbarkeitskette über die Gruppen).
pub fn acs4_wmp(images: u32, groups: u32) -> Vec<u8> {
    acs4_build(images, 0, 3, groups)
}

/// Gruppe `k` des Formulars `form` für [`acs4_wmp`]: Container (oben angeordnet, Textur,
/// Sichtbarkeit an die vorige Gruppe gebunden) mit 6 Knöpfen (Aktion, Kurzinfo, Bild), 2
/// Texten (Titel mit Ausdruck) und 2 Schiebern (Lautstärke, Position).
fn heavy_group(form: &str, k: u32, img: &dyn Fn(u32) -> String) -> Element {
    let link = |source: &str, pin: &str, target: &str, expr: Option<&str>| {
        let mut l = Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target);
        if let Some(e) = expr {
            l = l.attr("Expression", e);
        }
        l
    };
    let bindings = |links: Vec<Element>| {
        let mut b = Element::new("property").attr("name", "Bindings");
        b.children = links;
        b
    };
    let place = |x: i32, y: i32, w: i32, h: i32| {
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}"))
    };
    let control = |class: &str, name: String, props: Vec<Element>| {
        let mut p = Element::new("properties");
        p.children = props;
        Element::new("control")
            .attr("class", class)
            .attr("name", name)
            .child(p)
    };
    let g = format!("{form}G{k}");
    let mut controls = Element::new("controls");
    for b in 0..6u32 {
        let i = k * 10 + b;
        controls.children.push(control(
            "Button",
            format!("{g}B{b}"),
            vec![
                place(2 + 12 * b as i32, 1, 10, 10),
                prop("Skin", &format!("{}.img", img(i))),
                prop("Hint", &format!("Knopf {b} der Gruppe {k}")),
                prop("Cursor", "crHandPoint"),
                bindings(vec![
                    link("acPlayerPlayPause", "", "Action", None),
                    link(
                        "prvPlayerState",
                        "State",
                        "Visibility",
                        Some("If((Value > 0) AND (Value < 3), 1, (value + 1) MOD 2)"),
                    ),
                ]),
            ],
        ));
    }
    for t in 0..2u32 {
        controls.children.push(control(
            "TextDisplay",
            format!("{g}T{t}"),
            vec![
                place(80, 1 + 5 * t as i32, 40, 4),
                prop("Font", "Tahoma,-9,0,0"),
                prop("Alignment", "taLeftJustify"),
                bindings(vec![link(
                    "prvPlayingFileInfo",
                    "Title",
                    "Text",
                    Some("If(Value = 100, 0, Value)"),
                )]),
            ],
        ));
    }
    for s in 0..2u32 {
        controls.children.push(control(
            "Slider",
            format!("{g}S{s}"),
            vec![
                place(124, 1 + 5 * s as i32, 30, 4),
                prop("Orientation", "oHorizontal"),
                prop("Skin", &format!("{}.img", img(k * 10 + 6 + s))),
                bindings(vec![link(
                    if s == 0 {
                        "prvVolume"
                    } else {
                        "prvPlayerState"
                    },
                    if s == 0 { "Value" } else { "Position" },
                    "Value",
                    None,
                )]),
            ],
        ));
    }
    let mut props = vec![
        prop("Alignment", "laTop"),
        prop("SizeMinimal", "0,12"),
        prop("Texture", &format!("{}.img", img(k * 10 + 8))),
        prop("ClipChildren", "True"),
    ];
    if k > 0 {
        props.push(bindings(vec![link(
            &format!("{form}G{}", k - 1),
            "Visibility",
            "Visibility",
            Some("NOT (NOT Value)"),
        )]));
    }
    let mut c = item("LayoutContainer", &g, props);
    c.children.push(controls);
    c
}

/// Gemeinsamer Bau der ACS4-Testskins: `images` kleine Bilder, `big` große, `scripts`
/// Skripte, `groups` Gruppen je Formular ([`heavy_group`]).
fn acs4_build(images: u32, big: u32, scripts: u32, groups: u32) -> Vec<u8> {
    use crate::skin_bytes::{acs3_file, archive, info_block, zlib, Variant};
    let mut s = skin_with_forms();
    let mut names = Vec::new();
    for k in 0..images {
        let (w, h, n) = (16 + k % 128, 16 + (k * 7) % 96, 1 + k % 4);
        s.resources
            .push(image(&format!("Img{k}"), w, h, n, |f, x, y| {
                px((x * 3 + f * 40) as u8, (y * 5) as u8, (k % 256) as u8)
            }));
        names.push(format!("Img{k}"));
    }
    for k in 0..big {
        s.resources
            .push(image(&format!("Big{k}"), 1200, 800, 1, |_, x, y| {
                px((x / 5) as u8, (y / 4) as u8, (k * 30) as u8)
            }));
        names.push(format!("Big{k}"));
    }
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for k in 0..scripts {
        let mut src = String::new();
        for f in 0..50 {
            src.push_str(&format!(
                "function F{f}(X: Integer): Integer;\nbegin\n  if X > {f} then\n    Result := X * {k} + {f}\n  else\n    Result := F{f}(X + 1);\nend;\n\n"
            ));
        }
        src.push_str("procedure Execute;\nbegin\nend;\n");
        let bin = jam_skin_format::script::source::compile_fsxml(&src).unwrap();
        entries.push((format!("Script{k}.script"), bin));
    }
    for lang in [
        "english", "deutsch", "francais", "espanol", "italiano", "polski",
    ] {
        let mut text = String::from("[SkinCustoms]\r\n");
        for n in 0..500 {
            text.push_str(&format!("{n}={lang} {n}\r\n"));
        }
        let mut lng = vec![0xFF, 0xFE];
        lng.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        entries.push((format!("{lang}.lng"), lng));
    }
    for r in &s.resources {
        let (ext, data) = match r.kind {
            ResourceKind::Image => ("img", r.data.clone()),
            ResourceKind::Layout => {
                let (_, doc) = jam_skin_format::xml::read_any(&r.data).unwrap();
                let mut root = doc.into_single_root().unwrap();
                let img_names = names.clone();
                let img = move |i: u32| {
                    img_names
                        .get(i as usize % img_names.len().max(1))
                        .cloned()
                        .unwrap_or_default()
                };
                if root.name == "layout" && groups > 0 && !names.is_empty() {
                    if let Some(items) = root.children.iter_mut().find(|c| c.name == "items") {
                        for k in 0..groups {
                            items.children.push(heavy_group(&r.name, k, &img));
                        }
                    }
                }
                if r.name == "AIMPMainForm" && groups == 0 {
                    if let Some(items) = root.children.iter_mut().find(|c| c.name == "items") {
                        for n in &names {
                            items.children.push(item(
                                "LayoutContainer",
                                &format!("C{n}"),
                                vec![
                                    prop("Alignment", "laClient"),
                                    prop("Texture", &format!("{n}.img")),
                                    prop("Visible", "0"),
                                ],
                            ));
                        }
                    }
                }
                ("xml", jam_skin_format::xml::write_bxml(&root).unwrap())
            }
            ResourceKind::ImageSet => ("imgset", r.data.clone()),
            ResourceKind::Language => ("lng", r.data.clone()),
            ResourceKind::Script => ("script", r.data.clone()),
            ResourceKind::Font => ("ttf", r.data.clone()),
            _ => ("bin", r.data.clone()),
        };
        entries.push((format!("{}.{ext}", r.name), data));
    }
    let mut area = Vec::new();
    let mut toc = Vec::new();
    for (n, d) in &entries {
        toc.push((n.as_str(), area.len() as u32, d.len() as u32));
        area.extend_from_slice(d);
    }
    let arc = archive(&toc, &area);
    let info = info_block("Viele Bilder", "Test", "", None);
    acs3_file(Variant::Acs4, 9, Some(&info), arc.len() as u32, &zlib(&arc))
}

/// R2c (BUG-058): Kopf des ACS4-Musters [`acs4_frames`] (laTop, Breite × Höhe).
pub const FRAMES_TOP: (u32, u32) = (200, 40);
/// R2c: Höhe der Playlist (`PlaylistFrame`, Bild 200×120) im ACS4-Muster.
pub const FRAMES_PL_H: u32 = 120;
/// R2c: Höhe der Musikbibliothek (`MusicLibraryFrame`, Bild 200×80) im ACS4-Muster.
pub const FRAMES_ML_H: u32 = 80;
/// R2d: `InitialSize`-Breite des Hauptformulars im ACS4-Muster (breiter als
/// [`FRAMES_WIDE_THRESHOLD`]).
pub const FRAMES_INITIAL_W: u32 = 400;
/// R2d: `AutoHideParentSizeThreshold` des Containers `Wide` (rechts im Kopf, `AutoHide`).
pub const FRAMES_WIDE_THRESHOLD: u32 = 300;
/// R2c: Knopf `PlaylistFrame.Visible` → `Action` im Kopf.
pub const FRAMES_PL_BTN: (i32, i32, i32, i32) = (10, 10, 20, 20);
/// R2c: Knopf `MusicLibraryFrame.Visible` → `Action` im Kopf.
pub const FRAMES_ML_BTN: (i32, i32, i32, i32) = (40, 10, 20, 20);

/// R2c (BUG-058): eigenes ACS4-Muster nach den Befunden zu Messa und Deep Dark (keine fremden
/// Daten): Hauptformular (`InitialSize` 200×240) mit Kopf [`FRAMES_TOP`] und den Knöpfen
/// [`FRAMES_PL_BTN`] (`PlaylistFrame.Visible` → `Action`) und [`FRAMES_ML_BTN`]
/// (`MusicLibraryFrame.Visible` → `Action`); darunter die Dock-Bereiche `PLSite` (laClient,
/// `ControlName = PlaylistFrame`, das ablösbare Formular) und `MLSite` (laBottom,
/// `ControlName = MusicLibraryFrame`)
/// in ACS4-Schreibweise. Layouts als BXML (`.xml`), Bilder ACLIMG32 (`.img`). R2d: Kopf mit
/// `SizeMinimal` 200,40, `InitialSize` [`FRAMES_INITIAL_W`] breit und rechts im Kopf ein
/// Container `Wide` (60 breit, `AutoHide`, Schwelle [`FRAMES_WIDE_THRESHOLD`]) – wie die
/// breite Knopfgruppe von Deep Dark.
pub fn acs4_frames() -> Vec<u8> {
    acs4_frames_variant(FramesVariant::Stacked)
}

/// D0a/D0d: Bauart des Musters [`acs4_frames_variant`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramesVariant {
    /// wie bisher: Playlist (`laClient`) über der Bibliothek (`laBottom`)
    Stacked,
    /// nach dem Befund zu Messa (D0a): wie `Stacked`, die Playlist hat oben eine Reiterleiste
    /// `PlaylistTabs` ([`FRAMES_TABS_H`] hoch) und ihr Dock-Bereich eine Mindesthöhe
    /// (`SizeMinimal` 200,[`FRAMES_PL_H`])
    StackedTabs,
    /// nach dem Befund zu M5 (D0d): Playlist (`laLeft`, [`FRAMES_SIDE_PL_W`] breit) neben der
    /// Bibliothek (`laClient`), Reiterleiste wie `StackedTabs`
    Side,
    /// BUG-082: Playlist-Bereich `laClient` in einem eigenen Behälter ohne Textur (`laClient`),
    /// daneben die Bibliothek `laRight` mit fester Breite [`FRAMES_SIDE_ML_W`]
    SideNested,
}

/// BUG-082: Breite der Bibliothek in [`FramesVariant::SideNested`].
pub const FRAMES_SIDE_ML_W: u32 = 180;

/// D0a: Höhe der Reiterleiste in [`FramesVariant::StackedTabs`] und [`FramesVariant::Side`].
pub const FRAMES_TABS_H: u32 = 20;
/// D0d: Breite des Playlist-Bereichs in [`FramesVariant::Side`].
pub const FRAMES_SIDE_PL_W: u32 = 200;

/// [`acs4_frames`] in der Bauart `variant`.
pub fn acs4_frames_variant(variant: FramesVariant) -> Vec<u8> {
    use crate::skin_bytes::{acs3_file, archive, info_block, zlib, Variant};
    let (tw, th) = FRAMES_TOP;
    let bind = |src: &str, pin: &str| {
        Element::new("property").attr("name", "Bindings").child(
            Element::new("link")
                .attr("Source", src)
                .attr("SourcePin", pin)
                .attr("TargetPin", "Action"),
        )
    };
    let knob = |name: &str, (x, y, w, h): (i32, i32, i32, i32), src: &str| {
        Element::new("control")
            .attr("class", "Button")
            .attr("name", name)
            .child(
                Element::new("properties")
                    .child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,0,0")
                            .attr("margins", format!("{x},{y},0,0"))
                            .attr("Size", format!("{w},{h}")),
                    )
                    .child(prop("Skin", "Knob.img"))
                    .child(bind(src, "Visible")),
            )
    };
    let mut top = item(
        "LayoutContainer",
        "Top",
        vec![
            prop("Alignment", "laTop"),
            prop("Texture", "Head.img"),
            prop("SizeMinimal", &format!("{tw},{th}")),
        ],
    );
    top.children.push(
        Element::new("controls")
            .child(knob("BtnPlaylist", FRAMES_PL_BTN, "PlaylistFrame"))
            .child(knob("BtnLibrary", FRAMES_ML_BTN, "MusicLibraryFrame")),
    );
    top.children.push(Element::new("items").child(item(
        "LayoutContainer",
        "Wide",
        vec![
            prop("Alignment", "laRight"),
            prop("SizeMinimal", &format!("60,{th}")),
            prop("AutoHide", "True"),
            prop(
                "AutoHideParentSizeThreshold",
                &FRAMES_WIDE_THRESHOLD.to_string(),
            ),
        ],
    )));
    let site = |name: &str, align: &str, form: &str, min: Option<String>| {
        let mut props = vec![prop("Alignment", align), prop("ControlName", form)];
        if let Some(m) = min {
            props.push(prop("SizeMinimal", &m));
        }
        item("LayoutDockSite", name, props)
    };
    let main = match variant {
        FramesVariant::Stacked => layout(vec![
            top,
            site("PLSite", "laClient", "PlaylistFrame", None),
            site("MLSite", "laBottom", "MusicLibraryFrame", None),
        ]),
        FramesVariant::StackedTabs => layout(vec![
            top,
            site(
                "PLSite",
                "laClient",
                "PlaylistFrame",
                Some(format!("200,{FRAMES_PL_H}")),
            ),
            site("MLSite", "laBottom", "MusicLibraryFrame", None),
        ]),
        FramesVariant::Side => layout(vec![
            top,
            site(
                "PLSite",
                "laLeft",
                "PlaylistFrame",
                Some(format!("{FRAMES_SIDE_PL_W},{FRAMES_PL_H}")),
            ),
            site("MLSite", "laClient", "MusicLibraryFrame", None),
        ]),
        FramesVariant::SideNested => {
            let mut boxed = item(
                "LayoutContainer",
                "PLBox",
                vec![prop("Alignment", "laClient")],
            );
            boxed.children.push(Element::new("items").child(site(
                "PLSite",
                "laClient",
                "PlaylistFrame",
                Some(format!("{FRAMES_SIDE_PL_W},{FRAMES_PL_H}")),
            )));
            layout(vec![
                top,
                boxed,
                site(
                    "MLSite",
                    "laRight",
                    "MusicLibraryFrame",
                    Some(format!("{FRAMES_SIDE_ML_W},{FRAMES_PL_H}")),
                ),
            ])
        }
    };
    let tabs = variant != FramesVariant::Stacked;
    let frame = |name: &str, tex: &str, with_tabs: bool| {
        let mut body = item(
            "LayoutContainer",
            name,
            vec![prop("Alignment", "laClient"), prop("Texture", tex)],
        );
        if with_tabs {
            body.children.push(
                Element::new("controls").child(
                    Element::new("control")
                        .attr("class", "PlaylistTabs")
                        .attr("name", "Tabs")
                        .child(
                            Element::new("properties").child(
                                Element::new("property")
                                    .attr("name", "PlaceInfo")
                                    .attr("anchors", "1,1,1,0")
                                    .attr("margins", "0,0,0,0")
                                    .attr("Size", format!("{tw},{FRAMES_TABS_H}")),
                            ),
                        ),
                ),
            );
        }
        layout(vec![body])
    };
    let full = th + FRAMES_PL_H + FRAMES_ML_H;
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(
                Element::new("form").attr("name", "AIMPMainForm").child(
                    Element::new("properties")
                        .child(prop("InitialSize", &format!("{FRAMES_INITIAL_W},{full}"))),
                ),
            )
            // BUG-125 (Antwort 560): wie Messa/Deep Dark mit `InitialVisible` = False – der
            // kompakte Start kommt daher, nicht vom Format
            .child(
                Element::new("form")
                    .attr("name", "PlaylistFrame")
                    .child(Element::new("properties").child(prop("InitialVisible", "False"))),
            )
            .child(
                Element::new("form")
                    .attr("name", "MusicLibraryFrame")
                    .child(Element::new("properties").child(prop("InitialVisible", "False"))),
            ),
    );
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, doc) in [
        ("Schema", schema),
        ("AIMPMainForm", main),
        ("PlaylistFrame", frame("PLBody", "PLBody.img", tabs)),
        ("MusicLibraryFrame", frame("MLBody", "MLBody.img", false)),
    ] {
        entries.push((
            format!("{name}.xml"),
            jam_skin_format::xml::write_bxml(&doc).unwrap(),
        ));
    }
    for r in [
        image("Head", tw, th, 1, |_, _, _| px(60, 60, 60)),
        image("Knob", 20, 20, 1, |_, _, _| px(200, 200, 0)),
        image("PLBody", tw, FRAMES_PL_H, 1, |_, _, _| px(0, 0, 200)),
        image("MLBody", tw, FRAMES_ML_H, 1, |_, _, _| px(0, 160, 0)),
    ] {
        entries.push((format!("{}.img", r.name), r.data));
    }
    let mut area = Vec::new();
    let mut toc = Vec::new();
    for (n, d) in &entries {
        toc.push((n.as_str(), area.len() as u32, d.len() as u32));
        area.extend_from_slice(d);
    }
    let arc = archive(&toc, &area);
    let info = info_block("Klappen", "Test", "", None);
    acs3_file(Variant::Acs4, 9, Some(&info), arc.len() as u32, &zlib(&arc))
}

/// BUG-143: Größe des Hauptformulars von [`acs3_eq_placement`].
pub const EQP_MAIN: (u32, u32) = (353, 475);
/// BUG-143: Größe von `EqualizerFrame` in [`acs3_eq_placement`].
pub const EQP_EQ: (u32, u32) = (282, 144);
/// BUG-145: Höhe des Kopfs (`MainTop`) in [`acs3_eq_placement`].
pub const EQP_TOP_H: u32 = 168;
/// BUG-145: `SizeMinimal`-Höhe des Dock-Bereichs `PlaylistFrameSite` (zählt nicht).
pub const EQP_SITE_MIN_H: u32 = 333;
/// BUG-145: Mindesthöhe des eingebetteten `PlaylistFrame`.
pub const EQP_PL_MIN_H: u32 = 307;
/// BUG-143: `margins` von `Placement` in [`acs3_eq_placement`] (links, oben, rechts, unten).
pub const EQP_MARGINS: [i32; 4] = [14, 11, 14, 0];

/// BUG-143 (`skin-kompatibilitaet.md` §5, K12; eigener Nachbau der genannten Struktur): ACS3
/// Variante B mit Hauptformular ([`EQP_MAIN`]) und `EqualizerFrame` ([`EQP_EQ`],
/// `master="AIMPMainForm"`) mit `<property name="Placement" margins="14,11,14,0" value="2"/>`.
/// BUG-145 (Antwort 559 berichtigt): Hauptformular wie `NewSkin` ohne `InitialSize` – oben
/// `MainTop` (laTop, 168 hoch), darunter `PlaylistFrameSite` (laClient, `SizeMinimal` 353,333,
/// `ControlName` `PlaylistFrame`) mit eingebettetem `PlaylistFrame` (Mindestgröße 353×307):
/// Mindestgröße 353 × (168 + 307), das `SizeMinimal` des Docks zählt nicht.
/// `initial_visible`: Wert von `InitialVisible` am `EqualizerFrame` (`None` = fehlt).
pub fn acs3_eq_placement(initial_visible: Option<&str>) -> Vec<u8> {
    use crate::skin_bytes::{acs3_file, archive, info_block, legacy_img, zlib, Variant};
    let body = |name: &str, tex: &str| {
        layout(vec![item(
            "LayoutContainer",
            name,
            vec![prop("Alignment", "laClient"), prop("Texture", tex)],
        )])
    };
    let size = |(w, h): (u32, u32)| prop("InitialSize", &format!("{w},{h}"));
    let [l, t, r, b] = EQP_MARGINS;
    let mut eq_props = Element::new("properties").child(size(EQP_EQ)).child(
        Element::new("property")
            .attr("name", "Placement")
            .attr("margins", format!("{l},{t},{r},{b}"))
            .attr("value", "2"),
    );
    if let Some(v) = initial_visible {
        eq_props = eq_props.child(prop("InitialVisible", v));
    }
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "AIMPMainForm"))
            .child(Element::new("form").attr("name", "PlaylistFrame"))
            .child(
                Element::new("form")
                    .attr("name", "EqualizerFrame")
                    .attr("master", "AIMPMainForm")
                    .child(eq_props),
            ),
    );
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let (mw, _) = EQP_MAIN;
    let main = layout(vec![
        item(
            "LayoutContainer",
            "MainTop",
            vec![
                prop("Alignment", "laTop"),
                prop("SizeMinimal", &format!("0,{EQP_TOP_H}")),
                prop("Texture", "MainBody.img"),
            ],
        ),
        item(
            "LayoutDockSite",
            "PlaylistFrameSite",
            vec![
                prop("Alignment", "laClient"),
                prop("SizeMinimal", &format!("{mw},{EQP_SITE_MIN_H}")),
                prop("ControlName", "PlaylistFrame"),
            ],
        ),
    ]);
    let playlist = layout(vec![item(
        "LayoutContainer",
        "PLBody",
        vec![
            prop("Alignment", "laClient"),
            prop("SizeMinimal", &format!("{mw},{EQP_PL_MIN_H}")),
            prop("Texture", "EqBody.img"),
        ],
    )]);
    for (name, doc) in [
        ("Schema", schema),
        ("AIMPMainForm", main),
        ("PlaylistFrame", playlist),
        ("EqualizerFrame", body("EqBody", "EqBody.img")),
    ] {
        entries.push((
            format!("{name}.xml"),
            jam_skin_format::xml::write_bxml(&doc).unwrap(),
        ));
    }
    for (name, c) in [("MainBody", px(40, 40, 70)), ("EqBody", px(0, 120, 0))] {
        let pixels: Vec<u8> = (0..40 * 40).flat_map(|_| c).collect();
        let data = legacy_img(
            b"ASEIMG32",
            40,
            40,
            1,
            0,
            [0; 4],
            0,
            [0; 4],
            1,
            &pixels,
            &[1],
        );
        entries.push((format!("{name}.img"), data));
    }
    let mut area = Vec::new();
    let mut toc = Vec::new();
    for (n, d) in &entries {
        toc.push((n.as_str(), area.len() as u32, d.len() as u32));
        area.extend_from_slice(d);
    }
    let arc = archive(&toc, &area);
    let info = info_block("EqNebenan", "Test", "", None);
    acs3_file(Variant::B, 9, Some(&info), arc.len() as u32, &zlib(&arc))
}

/// BUG-125: Containerformat für [`bliss_like`] (§1 Formatgrenzen: gleiche Struktur).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlissFormat {
    /// ACS3 Variante B (BXML-Layouts, Bilder ASEIMG32, Dock-Bereich mit `ControlName`,
    /// `skin-migration.md` §1/§4.6)
    Acs3B,
    /// ACS4 (BXML-Layouts, Dock-Bereich mit `ControlName`)
    Acs4,
    /// ACS5 (SXML, Dock-Bereich mit `AllowedForms`, wie nach der Umwandlung)
    Acs5,
}

/// BUG-125: erwartete Anfangsgröße von [`bliss_like`] (6 + 195 + 400 + 6; BUG-145: die 400
/// kommen aus dem eingebetteten Formular, 412 − 2 · 6).
pub const BLISS_SIZE: (u32, u32) = (450, 607);

/// BUG-125 (`skin-kompatibilitaet.md` K2, Antwort 559, eigener Nachbau der genannten Struktur
/// von BlissLite): `mfShadow` (laClient, `SizeMinimal` 450,26, Textur) › `mfContent` (laClient,
/// `AlignmentMargins` 6,6,6,6) › `mfCaptionArea` (laTop, `SizeMinimal` 0,195, Textur) und der
/// Dock-Bereich `liPlaylistPane` (laClient, `SizeMinimal` 320,400 – zählt nicht, BUG-145 –,
/// `ContentExtends` 6,6,6,6, Playlist eingebettet, Mindestgröße 332×412); dazu `MusicLibraryFrame` als eigenes Fenster (kein Dock-Bereich).
/// Keine Angabe `InitialVisible`: alles beim ersten Start sichtbar.
pub fn bliss_like(format: BlissFormat) -> Vec<u8> {
    use crate::skin_bytes::{acs3_file, archive, info_block, legacy_img, zlib, Variant};
    let acs3 = format == BlissFormat::Acs3B;
    let acs4 = format == BlissFormat::Acs4 || acs3;
    let tex = |name: &str| {
        if acs4 {
            format!("{name}.img")
        } else {
            name.to_owned()
        }
    };
    let mut caption = item(
        "LayoutContainer",
        "mfCaptionArea",
        vec![
            prop("Alignment", "laTop"),
            prop("SizeMinimal", "0,195"),
            prop("Texture", &tex("Caption")),
        ],
    );
    caption.children.push(Element::new("items"));
    let mut site_props = vec![
        prop("Alignment", "laClient"),
        prop("SizeMinimal", "320,400"),
        prop("ContentExtends", "6,6,6,6"),
    ];
    if acs4 {
        site_props.push(prop("ControlName", "PlaylistFrame"));
    } else {
        site_props.push(
            Element::new("property")
                .attr("name", "AllowedForms")
                .attr("value", "PlaylistFrame")
                .attr("default", "PlaylistFrame")
                .child(Element::new("form").attr("name", "PlaylistFrame")),
        );
    }
    let site = item("LayoutDockSite", "liPlaylistPane", site_props);
    let mut content = item(
        "LayoutContainer",
        "mfContent",
        vec![
            prop("Alignment", "laClient"),
            prop("AlignmentMargins", "6,6,6,6"),
        ],
    );
    content
        .children
        .push(Element::new("items").child(caption).child(site));
    let mut shadow = item(
        "LayoutContainer",
        "mfShadow",
        vec![
            prop("Alignment", "laClient"),
            prop("SizeMinimal", "450,26"),
            prop("Texture", &tex("Shadow")),
        ],
    );
    shadow.children.push(Element::new("items").child(content));
    let main = layout(vec![shadow]);
    let body = |name: &str, t: &str, min: &str| {
        layout(vec![item(
            "LayoutContainer",
            name,
            vec![
                prop("Alignment", "laClient"),
                prop("Texture", &tex(t)),
                prop("SizeMinimal", min),
            ],
        )])
    };
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "AIMPMainForm"))
            .child(Element::new("form").attr("name", "PlaylistFrame"))
            .child(
                Element::new("form")
                    .attr("name", "MusicLibraryFrame")
                    .child(Element::new("properties").child(prop("InitialSize", "592,412"))),
            ),
    );
    let images = [
        image("Shadow", 40, 40, 1, |_, _, _| px(20, 20, 20)),
        image("Caption", 40, 40, 1, |_, _, _| px(60, 60, 90)),
        image("PLBody", 40, 40, 1, |_, _, _| px(0, 0, 200)),
        image("MLBody", 40, 40, 1, |_, _, _| px(0, 160, 0)),
    ];
    let docs = [
        ("Schema", schema),
        ("AIMPMainForm", main),
        // BUG-145 (Antwort 559 berichtigt): Mindestgröße des eingebetteten Formulars 332×412
        // einschließlich `ContentExtends` 6 → Dock 320×400; `SizeMinimal` des Docks zählt nicht
        ("PlaylistFrame", body("PLBody", "PLBody", "332,412")),
        ("MusicLibraryFrame", body("MLBody", "MLBody", "300,200")),
    ];
    if acs4 {
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        for (name, doc) in docs {
            entries.push((
                format!("{name}.xml"),
                jam_skin_format::xml::write_bxml(&doc).unwrap(),
            ));
        }
        for r in images {
            let data = if acs3 {
                // gleiche (einfarbige) Bilder als ASEIMG32, 40×40, ein Einzelbild
                let c = match r.name.as_str() {
                    "Shadow" => px(20, 20, 20),
                    "Caption" => px(60, 60, 90),
                    "PLBody" => px(0, 0, 200),
                    _ => px(0, 160, 0),
                };
                let pixels: Vec<u8> = (0..40 * 40).flat_map(|_| c).collect();
                legacy_img(
                    b"ASEIMG32",
                    40,
                    40,
                    1,
                    0,
                    [0; 4],
                    0,
                    [0; 4],
                    1,
                    &pixels,
                    &[1],
                )
            } else {
                r.data
            };
            entries.push((format!("{}.img", r.name), data));
        }
        let mut area = Vec::new();
        let mut toc = Vec::new();
        for (n, d) in &entries {
            toc.push((n.as_str(), area.len() as u32, d.len() as u32));
            area.extend_from_slice(d);
        }
        let arc = archive(&toc, &area);
        let info = info_block("BlissNachbau", "Test", "", None);
        let v = if acs3 { Variant::B } else { Variant::Acs4 };
        acs3_file(v, 9, Some(&info), arc.len() as u32, &zlib(&arc))
    } else {
        let mut s = Skin::new(None);
        for (name, doc) in docs {
            s.resources.push(Resource {
                kind: ResourceKind::Layout,
                name: name.into(),
                data: write_sxml(&doc).unwrap(),
            });
        }
        s.resources.extend(images);
        write_acs5(&s, &[7u8; 16]).unwrap().data
    }
}

/// R2 (BUG-056): Muster nach den Befunden des Spec-Teams zu M5 (eigener Nachbau, keine
/// fremden Daten): [`skin_with_forms`], dazu Provider im Schema – Zähler `ShowHideArt3`
/// (`Module` 2), Umschalter `VisWaveSeekBar` mit `Value1 = 0 AND Value2 = 2 AND Value3 = 0`,
/// `Notificator` (`StringOperatorConcatenatorNotificator`) und `RadioCaptureStatusHelper`
/// (`StringOperatorConcatenator`) an den Pins der Aufnahme, `NewCustomContextMenu1`
/// (`CustomContextMenu`) – und in der Schnellinfo `QFI` Elemente mit den genannten Quellen,
/// Aktionen und Menüs (je 4×4 rechts unten gestapelt).
pub fn skin_r2() -> Skin {
    let mut s = skin_with_forms();
    let link = |src: &str, pin: &str, target: &str| {
        Element::new("link")
            .attr("Source", src)
            .attr("SourcePin", pin)
            .attr("TargetPin", target)
    };
    let provider = |name: &str, class: &str, props: Vec<Element>, links: Vec<Element>| {
        let mut p = Element::new("properties");
        p.children = props;
        if !links.is_empty() {
            let mut b = Element::new("property").attr("name", "Bindings");
            b.children = links;
            p.children.push(b);
        }
        Element::new("provider")
            .attr("name", name)
            .attr("class", class)
            .child(p)
    };
    let providers = Element::new("providers")
        .child(provider(
            "ShowHideArt3",
            "LogicalOperatorCounter",
            vec![prop("Module", "2")],
            vec![],
        ))
        .child(provider(
            "VisWaveSeekBar",
            "LogicalOperatorCommutator",
            vec![prop(
                "Expression",
                "Value1 = 0 AND Value2 = 2 AND Value3 = 0",
            )],
            vec![
                link("prvPlayerState", "State", "Value1"),
                link("acPlayerRepeat", "State", "Value2"),
                link("acPlayerShuffle", "State", "Value3"),
            ],
        ))
        .child(provider(
            "Notificator",
            "StringOperatorConcatenatorNotificator",
            vec![prop("Expression", "%TextValue1 / %TextValue2")],
            vec![
                link("acPlayerRadioCapture", "RecordingFileName", "Value1"),
                link("prvPlaylistManager", "ActivePlaylistName", "Value2"),
            ],
        ))
        .child(provider(
            "RadioCaptureStatusHelper",
            "StringOperatorConcatenator",
            vec![prop("Expression", "%Value1")],
            vec![link("acPlayerRadioCapture", "State", "Value1")],
        ))
        .child(provider(
            "NewCustomContextMenu1",
            "CustomContextMenu",
            vec![],
            vec![],
        ));
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "Schema" {
            let mut root = jam_skin_format::xml::read_sxml(&r.data)
                .unwrap()
                .roots
                .remove(0);
            root.children.push(providers.clone());
            r.data = write_sxml(&root).unwrap();
        }
    }
    // Elemente der Schnellinfo, je 4×4 rechts unten
    let mut k = 0;
    let mut at = || {
        k += 1;
        (136 - (k % 8) * 4, 36 - (k / 8) * 4, 4, 4)
    };
    let shown = |name: &str, r, src: &str, pin: &str, expr: Option<&str>| {
        let mut l = Element::new("link")
            .attr("Source", src)
            .attr("SourcePin", pin)
            .attr("TargetPin", "Visibility");
        if let Some(x) = expr {
            l = l.attr("Expression", x);
        }
        let (x, y, w, h) = r;
        Element::new("control")
            .attr("class", "TextDisplay")
            .attr("name", name)
            .child(
                Element::new("properties")
                    .child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,0,0")
                            .attr("margins", format!("{x},{y},0,0"))
                            .attr("Size", format!("{w},{h}")),
                    )
                    .child(Element::new("property").attr("name", "Bindings").child(l)),
            )
    };
    let act = |name: &str, r, src: &str, pin: &str| {
        bound_at(
            "Button",
            name,
            r,
            vec![prop("Skin", "Play"), prop("FramesPerState", "4")],
            (src, pin, "Action"),
        )
    };
    let mut controls = vec![
        bound_at(
            "TextDisplay",
            "QName",
            (4, 4, 100, 14),
            vec![Element::new("property")
                .attr("name", "Font")
                .child(prop("Color", "-1"))],
            ("prvQFI", "FileName", "DisplayValue"),
        ),
        act("QClose", QFI_CLOSE, "prvQFI", "ActionClose"),
        cover_ctl("QCover", QFI_COVER, "prvQFI", true),
        rating_ctl("QRating", QFI_RATING, "prvQFI"),
        // (a) Ausdrücke mit Ersatz-Rangfolge
        shown(
            "SizeAnimTimer1",
            at(),
            "prvPlayerState",
            "State",
            Some("Value > 0 AND Value < 39"),
        ),
        shown("WaveBar", at(), "VisWaveSeekBar", "Result", None),
    ];
    // (b) Quellen
    for (src, pin) in [
        ("acPlayerRadioCapture", "State"),
        ("acPlayerRadioCapture", "Flashing"),
        ("acPlayerRadioCapture", "RecordingFileName"),
        ("acPlayerStop", "Flashing"),
        ("acPlayerPauseOnNextTrack", "Flashing"),
        ("prvScheduler", "Flashing"),
        ("TrayControl", "State"),
        ("prvPlayerState", "TrackDuration"),
        ("prvPlayerState", "TrackPosition"),
        ("prvPlayerState", "TrackSelection"),
        ("prvPlaylistManager", "ActivePlaylistName"),
        ("Notificator", "Result"),
        ("RadioCaptureStatusHelper", "Result"),
    ] {
        let name = format!("Src{src}{pin}");
        controls.push(shown(&name, at(), src, pin, None));
    }
    // (c) Aktionen, R1
    for (name, src, pin) in [
        ("ToTray", "TrayControl", "MinimizedToTray"),
        ("ArtToggle", "ShowHideArt3", "Position"),
        ("CustomMenu", "NewCustomContextMenu1", "ContextMenu"),
        (
            "InfoAtCursor",
            "acPlayableFileShowFileInfoAtCursor",
            "Action",
        ),
        ("QFolder", "prvQFI", "FileName"),
    ] {
        controls.push(act(name, at(), src, pin));
    }
    // (d) Menüs
    for m in [
        "pmNewPlaylist",
        "pmPlaylistTabs",
        "pmTray",
        "CopyToClipboardContextMenu",
    ] {
        controls.push(menu_button(m, at(), m));
    }
    for r in &mut s.resources {
        if r.kind == ResourceKind::Layout && r.name == "QFI" {
            *r = simple_form("QFI", "QFIBg", controls.clone());
        }
    }
    s
}

/// [`skin_r2`] als ACS5-Datei.
pub fn acs5_r2() -> Vec<u8> {
    write_acs5(&skin_r2(), &[7u8; 16]).unwrap().data
}

/// BUG-137 (`skin-kompatibilitaet.md` §3): Muster der Layout-Umschaltung per Skript wie Charm/M5.
/// Hauptformular: Kopf (200×30), `ModernPane` (links, 150 breit, nur Layout 1), `ClassicBar`
/// (unten, 40 hoch, nur Layout 2), Dock-Bereich `LibSite` mit `Lib` (300×200). Eigenes Fenster
/// `opt` mit drei Knöpfen (`Tag` 0/1/2, `OnClick` = `ThemeClickHandler`). Zähler
/// Der Dock-Bereich hat `ContentExtends` 9,9,9,9, die Bibliothek einen 9-px-Rahmen
/// (`AlignmentMargins`) – abgedockt ist ihr Fenster Dock-Bereich + 18 (wie Charm).
/// `ThemeSettingLayout` (Module 3, ohne Binding) mit Skript `Execute(var ALayout)`: Layout 1 –
/// kein Abdocken (`Restriction`), Layout 2 – Bibliothek abgedockt und im Menü. Der Handler
/// setzt die Position und verkleinert das Hauptfenster auf die Mindestgröße (`Width`/`Height`
/// = 1), wenn es nicht maximiert ist.
pub fn acs5_layout_switch() -> Vec<u8> {
    layout_switch_skin(false, true)
}

/// BUG-142: wie [`acs5_layout_switch`], der Handler setzt aber nur die Position (kein
/// `Width`/`Height` = 1), und das Hauptfenster beginnt mit 320×240 – kleiner als die
/// Mindestgröße von Modern (450 breit).
pub fn acs5_layout_switch_no_resize() -> Vec<u8> {
    layout_switch_skin(false, false)
}

/// BUG-138 (`skin-kompatibilitaet.md` §4): wie [`acs5_layout_switch`], die Layout-Wahl aber wie
/// M5 als `Switch` mit `Tag`, `OnClick` = `ThemeClickHandler` und Bindungen nur für
/// `Accessibility` (`Value <> N`) und `State` (`Value = N`) an `ThemeSettingLayout.Position`.
pub fn acs5_layout_switch_m5() -> Vec<u8> {
    layout_switch_skin(true, true)
}

/// BUG-146: Lage der Steuerelemente der Bibliothek in [`acs5_layout_switch_lib_controls`]
/// (im Fenster der abgedockten Bibliothek; Rahmen 9 px): Menüknopf (`PopupMenu` =
/// `pmMainMenu`) links im Kopf.
pub const LIBC_MENU: (i32, i32, i32, i32) = (9 + 2, 9 + 2, 16, 16);
/// BUG-146: Schließen (`Lib.Visible` → `Action`) rechts im Kopf (Abstand von rechts 9 + 2).
pub const LIBC_CLOSE_RIGHT: i32 = 9 + 2 + 16;
/// BUG-146: freie Fläche im Kopf (zum Ziehen), Lage im Fenster.
pub const LIBC_HEAD_FREE: (i32, i32) = (9 + 100, 9 + 10);
/// BUG-146: `SearchEdit` (Tabelle) in der Fußleiste; Lage von unten (9 + 20 Fußleiste).
pub const LIBC_SEARCH: (i32, i32, i32) = (9 + 2, 120, 16);
/// BUG-146: Farben der Knöpfe bzw. des Kopfs (zum Wiederfinden im Bild).
pub const LIBC_HEAD_COLOR: [u8; 4] = px(90, 40, 40);

/// BUG-146: wie [`acs5_layout_switch`], die Bibliothek hat aber wie in Charm/M5 Kopf (Menüknopf,
/// Schließen, freie Fläche zum Ziehen) und Fußleiste (`SearchEdit` der Tabelle) um die Tabelle.
pub fn acs5_layout_switch_lib_controls() -> Vec<u8> {
    layout_switch_skin_with(false, true, true)
}

fn layout_switch_skin(switches: bool, resize: bool) -> Vec<u8> {
    layout_switch_skin_with(switches, resize, false)
}

fn layout_switch_skin_with(switches: bool, resize: bool, lib_controls: bool) -> Vec<u8> {
    let initial = if resize { "500,400" } else { "320,240" };
    let schema = r#"<skin>
  <providers>
    <provider name="ThemeSettingLayout" class="ScriptableOperatorCounter">
      <properties><property name="Module" value="3"/><property name="Script" value="sLayout"/></properties>
    </provider>
    <provider name="ThemeClickHandler" class="ScriptableEventHandler">
      <properties><property name="Script" value="sClick"/></properties>
    </provider>
  </providers>
  <forms>
    <form name="AIMPMainForm"><properties><property name="InitialSize" value="INITIAL"/></properties></form>
    <form name="Lib"><properties><property name="DisplayName" value="Library"/></properties></form>
    <form name="opt" master="AIMPMainForm">
      <properties><property name="InitialSize" value="120,40"/><property name="DisplayName" value="Skin Settings"/></properties>
    </form>
  </forms>
</skin>"#
        .replace("INITIAL", initial);
    let vis = |expr: &str| {
        format!(
            r#"<property name="Bindings"><link Source="ThemeSettingLayout" SourcePin="Position" TargetPin="Visibility" Expression="{expr}"/></property>"#
        )
    };
    let main = format!(
        r#"<layout><items>
  <item class="LayoutContainer" name="Head"><properties><property name="Alignment" value="laTop"/><property name="SizeMinimal" value="200,30"/></properties></item>
  <item class="LayoutContainer" name="Nav"><properties><property name="Alignment" value="laLeft"/><property name="SizeMinimal" value="0,0"/>
    <property name="AutoHide" value="True"/><property name="AutoHideParentSizeThreshold" value="400"/></properties></item>
  <item class="LayoutContainer" name="CompactHost"><properties><property name="Alignment" value="laTop"/><property name="SizeMinimal" value="0,48"/>
    <property name="Bindings"><link Source="Nav" SourcePin="Visibility" TargetPin="Visibility" Expression="NOT Value"/></property></properties></item>
  <item class="LayoutContainer" name="ModernPane"><properties><property name="Alignment" value="laLeft"/><property name="SizeMinimal" value="150,0"/>{}</properties></item>
  <item class="LayoutContainer" name="ClassicBar"><properties><property name="Alignment" value="laBottom"/><property name="SizeMinimal" value="0,40"/>{}</properties></item>
  <item class="LayoutDockSite" name="LibSite"><properties><property name="Alignment" value="laClient"/><property name="ContentExtends" value="9,9,9,9"/>
    <property name="AllowedForms" value="Lib" default="Lib"><form name="Lib"/></property></properties></item>
</items></layout>"#,
        vis("Value = 1"),
        vis("Value = 2")
    );
    // Bibliothek mit 9 px Rahmen um den Inhalt (angedockt durch ContentExtends verdeckt)
    let lib_plain = r#"<layout><items>
  <item class="LayoutContainer" name="LibFrame"><properties><property name="Alignment" value="laClient"/><property name="AlignmentMargins" value="9,9,9,9"/></properties>
    <items><item class="LayoutContainer" name="LibBody"><properties><property name="Alignment" value="laClient"/><property name="SizeMinimal" value="300,200"/></properties>
      <controls><control link="MLTable" name="LibTable"><properties><property name="PlaceInfo" anchors="1,1,1,1" margins="0,0,0,0" Size="10,10"/></properties></control></controls></item></items></item>
</items></layout>"#;
    let c = |p: [u8; 4]| {
        let v = 0xFF00_0000u32 | u32::from(p[2]) << 16 | u32::from(p[1]) << 8 | u32::from(p[0]);
        (v as i32).to_string()
    };
    let (mx, my, mw, mh) = LIBC_MENU;
    let (sx, sw, sh) = LIBC_SEARCH;
    let lib_controls_xml = format!(
        r#"<layout><items>
  <item class="LayoutContainer" name="LibFrame"><properties><property name="Alignment" value="laClient"/><property name="AlignmentMargins" value="9,9,9,9"/></properties>
    <items>
    <item class="LayoutContainer" name="LibHead"><properties><property name="Alignment" value="laTop"/><property name="SizeMinimal" value="0,20"/><property name="SizeMaximal" value="0,20"/>
      <property name="Color"><property name="Value" value="{head}"/></property></properties>
      <controls>
        <control class="Button" name="LibMenu"><properties><property name="PlaceInfo" anchors="1,1,0,0" margins="{m0},{m1},0,0" Size="{mw},{mh}"/>
          <property name="Color"><property name="Value" value="{menu}"/></property><property name="PopupMenu" value="pmMainMenu"/></properties></control>
        <control class="Button" name="LibClose"><properties><property name="PlaceInfo" anchors="0,1,1,0" margins="0,2,2,0" Size="16,16"/>
          <property name="Color"><property name="Value" value="{close}"/></property>
          <property name="Bindings"><link Source="Lib" SourcePin="Visible" TargetPin="Action"/></property></properties></control>
      </controls></item>
    <item class="LayoutContainer" name="LibFoot"><properties><property name="Alignment" value="laBottom"/><property name="SizeMinimal" value="0,20"/><property name="SizeMaximal" value="0,20"/>
      <property name="Color"><property name="Value" value="{head}"/></property></properties>
      <controls>
        <control class="SearchEdit" name="LibSearch"><properties><property name="PlaceInfo" anchors="1,1,0,0" margins="{s0},2,0,0" Size="{sw},{sh}"/>
          <property name="Font"><property name="Name" value="Tahoma"/><property name="Height" value="-9"/><property name="Color" value="-1"/></property></properties></control>
      </controls></item>
    <item class="LayoutContainer" name="LibBody"><properties><property name="Alignment" value="laClient"/><property name="SizeMinimal" value="300,200"/></properties>
      <controls><control link="MLTable" name="LibTable"><properties><property name="PlaceInfo" anchors="1,1,1,1" margins="0,0,0,0" Size="10,10"/></properties></control></controls></item>
    </items></item>
</items></layout>"#,
        head = c(LIBC_HEAD_COLOR),
        menu = c(px(200, 200, 0)),
        close = c(px(220, 0, 0)),
        m0 = mx - 9,
        m1 = my - 9,
        s0 = sx - 9,
    );
    let lib: &str = if lib_controls {
        &lib_controls_xml
    } else {
        lib_plain
    };
    let button = |k: i32| {
        let (class, binds) = if switches {
            (
                "Switch",
                format!(
                    r#"<property name="Bindings"><link Source="ThemeSettingLayout" SourcePin="Position" TargetPin="Accessibility" Expression="Value &lt;&gt; {k}"/><link Source="ThemeSettingLayout" SourcePin="Position" TargetPin="State" Expression="Value = {k}"/></property>"#
                ),
            )
        } else {
            ("Button", String::new())
        };
        format!(
            r#"<control class="{class}" name="B{k}"><properties>
  <property name="PlaceInfo" anchors="1,1,0,0" margins="{x},0,0,0" Size="40,40"/>
  <property name="Tag" value="{k}"/><property name="OnClick" value="ThemeClickHandler"/>{binds}</properties></control>"#,
            x = k * 40
        )
    };
    let opt = format!(
        "<layout><controls>{}{}{}</controls></layout>",
        button(0),
        button(1),
        button(2)
    );
    let click = "procedure Execute(Sender, Arguments: TComponent);
var
  ALayout: Integer;
begin
  ALayout := Sender.Get('Tag');
  if ALayout <> FindObject('ThemeSettingLayout').Get('Position') then
  begin
    FindObject('ThemeSettingLayout').Set('Position', ALayout);
    if FindObject('AIMPMainForm').Get('WindowState') = 'wsNormal' then
    begin
      FindObject('AIMPMainForm').Set('Height', 1);
      FindObject('AIMPMainForm').Set('Width', 1);
    end;
  end;
end;";
    let click_no_resize = "procedure Execute(Sender, Arguments: TComponent);
begin
  FindObject('ThemeSettingLayout').Set('Position', Sender.Get('Tag'));
end;";
    let click = if resize { click } else { click_no_resize };
    let layout = "procedure Execute(var ALayout: Integer);
begin
  if ALayout = 1 then
    FindObject('LibSite').Set('Restriction', 'NoUndocking')
  else
    FindObject('LibSite').Set('Restriction', 'None');
  if ALayout = 2 then
  begin
    FindObject('Lib').Set('RegisterInMenu', True);
    FindObject('Lib').Undock;
  end
  else
  begin
    FindObject('Lib').Set('RegisterInMenu', False);
    FindObject('Lib').Dock;
  end;
end;";
    let mut s = Skin::new(None);
    for (name, text) in [
        ("Schema", schema),
        ("AIMPMainForm", main),
        ("Lib", lib.to_owned()),
        ("opt", opt),
    ] {
        let doc = jam_skin_format::xml::read_text_xml(&text).unwrap();
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc.roots[0]).unwrap(),
        });
    }
    for (name, src) in [("sClick", click), ("sLayout", layout)] {
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: name.into(),
            data: jam_skin_format::script::write_fsxml(
                &jam_skin_format::script::source::compile(src).unwrap(),
            )
            .unwrap(),
        });
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}

/// Mindestgrößen des Hauptformulars von [`acs5_layout_switch`] je Layout (Standard, Modern,
/// Classic mit abgedockter Bibliothek).
/// BUG-137 Nachtrag (a): wie Charm `mwNavigation`/`mwCompactNavigationHost` blendet sich `Nav`
/// unter 400 Pixeln Breite aus, dann erscheint `CompactHost` (48 hoch) – in Standard (300) und
/// Classic (200), nicht in Modern (450).
pub const LAYOUT_SWITCH_MIN: [(u32, u32); 3] = [(300, 278), (450, 230), (200, 118)];

/// BUG-140 (M5 Modern): Muster wie M5 – Hauptformular mit zwei Dock-Bereichen nebeneinander,
/// `LayoutDockSite1` (Bibliothek `ml`, mit `MLTable`) und `LayoutDockSite` (`playlistframe`,
/// Playlist `PLList` und Zähler `PLInfo`). Das Zählerskript von `ThemeSettingLayout` docht
/// in Standard (0) die Playlist ab (eigenes Fenster) und in Modern (1) beide wieder an, mit
/// `Restriction` `NoUndocking`; Fenster `opt` mit den Schaltern (`Switch`, `Tag`, `OnClick`).
pub fn acs5_m5_dock_switch() -> Vec<u8> {
    m5_dock_switch(true)
}

/// BUG-140 (Antwort 573): wie [`acs5_m5_dock_switch`], die Playlist bleibt aber in beiden
/// Layouts in `LayoutDockSite`; das Skript ruft für das schon angedockte Formular `Dock`,
/// `Set('Visible', True)` und `Set('RegisterInMenu', True)` wie M5.
pub fn acs5_m5_dock_on_docked() -> Vec<u8> {
    m5_dock_switch(false)
}

fn m5_dock_switch(undock_in_standard: bool) -> Vec<u8> {
    let schema = r#"<skin>
  <providers>
    <provider name="ThemeSettingLayout" class="ScriptableOperatorCounter">
      <properties><property name="Module" value="2"/><property name="Script" value="sLayout"/></properties>
    </provider>
    <provider name="ThemeClickHandler" class="ScriptableEventHandler">
      <properties><property name="Script" value="sClick"/></properties>
    </provider>
  </providers>
  <forms>
    <form name="AIMPMainForm"><properties><property name="InitialSize" value="600,300"/></properties></form>
    <form name="ml"/>
    <form name="playlistframe"/>
    <form name="opt" master="AIMPMainForm"><properties><property name="InitialSize" value="80,40"/></properties></form>
  </forms>
</skin>"#;
    let main = r#"<layout><items>
  <item class="LayoutContainer" name="Row"><properties><property name="Alignment" value="laClient"/><property name="LayoutDirection" value="ldHorizontal"/></properties>
    <items>
      <item class="LayoutDockSite" name="LayoutDockSite1"><properties><property name="Alignment" value="laClient"/>
        <property name="AllowedForms" value="ml" default="ml"><form name="ml"/></property></properties></item>
      <item class="LayoutDockSite" name="LayoutDockSite"><properties><property name="Alignment" value="laClient"/><property name="AlignmentLevel" value="1"/>
        <property name="AllowedForms" value="playlistframe" default="playlistframe"><form name="playlistframe"/></property></properties></item>
    </items></item>
</items></layout>"#;
    let ml = r#"<layout><items>
  <item class="LayoutContainer" name="mlBody"><properties><property name="Alignment" value="laClient"/><property name="SizeMinimal" value="200,200"/></properties>
    <controls><control link="MLTable" name="mlTable"><properties><property name="PlaceInfo" anchors="1,1,1,1" margins="0,0,0,0" Size="10,10"/></properties></control></controls></item>
</items></layout>"#;
    let pl = r#"<layout><items>
  <item class="LayoutContainer" name="plBody"><properties><property name="Alignment" value="laClient"/><property name="SizeMinimal" value="200,200"/></properties>
    <controls>
      <control link="Playlist" name="PLList"><properties><property name="PlaceInfo" anchors="1,1,1,1" margins="0,0,0,20" Size="10,10"/></properties></control>
      <control class="TextDisplay" name="PLInfo"><properties><property name="PlaceInfo" anchors="1,0,1,1" margins="0,0,0,0" Size="10,20"/>
        <property name="Bindings"><link Source="Playlist" SourcePin="ContentInfo" TargetPin="DisplayValue"/></property></properties></control>
    </controls></item>
</items></layout>"#;
    let switch = |k: i32| {
        format!(
            r#"<control class="Switch" name="ch{k}"><properties>
  <property name="PlaceInfo" anchors="1,1,0,0" margins="{x},0,0,0" Size="40,40"/>
  <property name="Tag" value="{k}"/><property name="OnClick" value="ThemeClickHandler"/>
  <property name="Bindings"><link Source="ThemeSettingLayout" SourcePin="Position" TargetPin="State" Expression="Value = {k}"/></property></properties></control>"#,
            x = k * 40
        )
    };
    let opt = format!(
        "<layout><controls>{}{}</controls></layout>",
        switch(0),
        switch(1)
    );
    let click = "procedure Execute(Sender, Arguments: TComponent);
begin
  if Sender.Get('Tag') <> FindObject('ThemeSettingLayout').Get('Position') then
    FindObject('ThemeSettingLayout').Set('Position', Sender.Get('Tag'));
end;";
    let layout = if undock_in_standard {
        "procedure Execute(var ALayout: Integer);
begin
  if ALayout = 1 then
  begin
    FindObject('LayoutDockSite').Set('Restriction', 'NoUndocking');
    FindObject('playlistframe').Dock;
    FindObject('ml').Dock;
  end
  else
  begin
    FindObject('LayoutDockSite').Set('Restriction', 'None');
    FindObject('playlistframe').Undock;
  end;
end;"
    } else {
        "procedure Execute(var ALayout: Integer);
begin
  if ALayout = 1 then
    FindObject('LayoutDockSite').Set('Restriction', 'NoUndocking')
  else
    FindObject('LayoutDockSite').Set('Restriction', 'None');
  FindObject('playlistframe').Dock;
  FindObject('playlistframe').Set('Visible', True);
  FindObject('playlistframe').Set('RegisterInMenu', True);
  FindObject('ml').Dock;
  FindObject('ml').Set('Visible', True);
end;"
    };
    let mut s = Skin::new(None);
    for (name, text) in [
        ("Schema", schema.to_owned()),
        ("AIMPMainForm", main.to_owned()),
        ("ml", ml.to_owned()),
        ("playlistframe", pl.to_owned()),
        ("opt", opt),
    ] {
        let doc = jam_skin_format::xml::read_text_xml(&text).unwrap();
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc.roots[0]).unwrap(),
        });
    }
    for (name, src) in [("sClick", click), ("sLayout", layout)] {
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: name.into(),
            data: jam_skin_format::script::write_fsxml(
                &jam_skin_format::script::source::compile(src).unwrap(),
            )
            .unwrap(),
        });
    }
    write_acs5(&s, &[7u8; 16]).unwrap().data
}
