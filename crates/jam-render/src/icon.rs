//! Fensterbild und Anwendungskennung (U1, eigene Festlegung, Rückfrage 152).
//!
//! - X11: `_NET_WM_ICON` mit 32, 64 und 128 px (aus dem SVG gerasterte, eingecheckte PNGs unter
//!   `packaging/common/icons/hicolor`, erzeugt mit `make icons`), WM_CLASS
//!   `jamplayer`/`io.github.blacki73.JamPlayer`.
//! - Wayland: `app_id` = `io.github.blacki73.JamPlayer`; das Bild kommt dort aus der
//!   Desktop-Datei gleichen Namens, zusätzlich (S12, BUG-069) als Fensterbild über
//!   `xdg-toplevel-icon-v1`, wo der Compositor das Protokoll anbietet.
//! - Skin-Editor (F5b, Rückfrage 375): nach [`set_app`]`(`[`App::SkinEditor`]`)` eigenes Symbol,
//!   `app_id`/Klasse `io.github.blacki73.JamPlayer.SkinEditor`, Instanz `jam-skin-editor`.

use std::sync::OnceLock;

/// Anwendungskennung des Players (Wayland `app_id`, X11-Klasse, Name der Desktop-Datei).
pub const APP_ID: &str = "io.github.blacki73.JamPlayer";
/// X11-Instanzname des Players (WM_CLASS, erster Teil).
pub const INSTANCE: &str = "jamplayer";
/// Anwendungskennung des Skin-Editors.
pub const EDITOR_APP_ID: &str = "io.github.blacki73.JamPlayer.SkinEditor";
/// X11-Instanzname des Skin-Editors.
pub const EDITOR_INSTANCE: &str = "jam-skin-editor";

/// Welches Programm läuft (Symbol, Kennung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    /// JamPlayer (Vorgabe)
    Player,
    /// Skin-Editor
    SkinEditor,
}

static APP: OnceLock<App> = OnceLock::new();

/// Programm festlegen (einmal beim Start, vor dem ersten Fenster; Vorgabe: Player).
pub fn set_app(app: App) {
    let _ = APP.set(app);
}

/// Laufendes Programm.
pub fn app() -> App {
    APP.get().copied().unwrap_or(App::Player)
}

/// Anwendungskennung des laufenden Programms.
pub fn app_id() -> &'static str {
    match app() {
        App::Player => APP_ID,
        App::SkinEditor => EDITOR_APP_ID,
    }
}

/// X11-Instanzname des laufenden Programms.
pub fn instance() -> &'static str {
    match app() {
        App::Player => INSTANCE,
        App::SkinEditor => EDITOR_INSTANCE,
    }
}

const EDITOR_PNGS: [&[u8]; 3] = [
    include_bytes!(
        "../../../packaging/common/icons/hicolor/32x32/apps/io.github.blacki73.JamPlayer.SkinEditor.png"
    ),
    include_bytes!(
        "../../../packaging/common/icons/hicolor/64x64/apps/io.github.blacki73.JamPlayer.SkinEditor.png"
    ),
    include_bytes!(
        "../../../packaging/common/icons/hicolor/128x128/apps/io.github.blacki73.JamPlayer.SkinEditor.png"
    ),
];

const PNGS: [&[u8]; 3] = [
    include_bytes!(
        "../../../packaging/common/icons/hicolor/32x32/apps/io.github.blacki73.JamPlayer.png"
    ),
    include_bytes!(
        "../../../packaging/common/icons/hicolor/64x64/apps/io.github.blacki73.JamPlayer.png"
    ),
    include_bytes!(
        "../../../packaging/common/icons/hicolor/128x128/apps/io.github.blacki73.JamPlayer.png"
    ),
];

/// Ein Fensterbild: Kantenlänge und RGBA (nicht vormultipliziert).
pub struct IconImage {
    /// Kantenlänge in Pixeln.
    pub size: u32,
    /// Pixel zeilenweise, je 4 Byte R, G, B, A.
    pub rgba: Vec<u8>,
}

/// S12 (BUG-069): eingebettete Symbole des Players als PNG-Dateien (Kantenlänge, Daten) für
/// die Desktop-Integration des AppImage.
pub fn png_files() -> Vec<(u32, &'static [u8])> {
    [32, 64, 128].into_iter().zip(PNGS).collect()
}

/// S12 (BUG-069): Fensterbild für winit (128 px des laufenden Programms); unter Wayland über
/// `xdg-toplevel-icon-v1`, wo der Compositor es anbietet.
pub fn window_icon() -> Option<winit::icon::Icon> {
    let img = images().into_iter().max_by_key(|i| i.size)?;
    winit::icon::RgbaIcon::new(img.rgba, img.size, img.size)
        .ok()
        .map(Into::into)
}

/// BUG-096: Ziehbild für Strg+Ziehen zum Andocken (kleinstes Programmbild, 32 px).
pub fn drag_icon() -> Option<winit::icon::Icon> {
    let img = images().into_iter().min_by_key(|i| i.size)?;
    winit::icon::RgbaIcon::new(img.rgba, img.size, img.size)
        .ok()
        .map(Into::into)
}

/// Eingebettete Fensterbilder (32, 64, 128 px) des laufenden Programms.
pub fn images() -> Vec<IconImage> {
    images_of(app())
}

/// Eingebettete Fensterbilder (32, 64, 128 px) von `app`.
pub fn images_of(app: App) -> Vec<IconImage> {
    let pngs = match app {
        App::Player => &PNGS,
        App::SkinEditor => &EDITOR_PNGS,
    };
    pngs.iter()
        .filter_map(|bytes| {
            let mut r = png::Decoder::new(std::io::Cursor::new(*bytes))
                .read_info()
                .ok()?;
            let mut buf = vec![0; r.output_buffer_size()];
            let info = r.next_frame(&mut buf).ok()?;
            (info.color_type == png::ColorType::Rgba
                && info.bit_depth == png::BitDepth::Eight
                && info.width == info.height)
                .then(|| IconImage {
                    size: info.width,
                    rgba: buf[..info.buffer_size()].to_vec(),
                })
        })
        .collect()
}

/// Inhalt von `_NET_WM_ICON` (EWMH): je Bild Breite, Höhe, dann Pixel als ARGB (nicht
/// vormultipliziert), zeilenweise.
pub fn net_wm_icon() -> Vec<u32> {
    let mut out = Vec::new();
    for img in images() {
        out.push(img.size);
        out.push(img.size);
        out.extend(img.rgba.as_chunks::<4>().0.iter().map(|p| {
            u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])
        }));
    }
    out
}

/// Setzt `_NET_WM_ICON` am X11-Fenster `window` (eigene Verbindung zum X-Server).
pub fn set_x11_icon(window: u32) -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
    use x11rb::wrapper::ConnectionExt as _;
    let (conn, _) =
        x11rb::rust_connection::RustConnection::connect(None).map_err(|e| e.to_string())?;
    let atom = conn
        .intern_atom(false, b"_NET_WM_ICON")
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .atom;
    conn.change_property32(
        PropMode::REPLACE,
        window,
        atom,
        AtomEnum::CARDINAL,
        &net_wm_icon(),
    )
    .map_err(|e| e.to_string())?;
    // Abschluss abwarten (die Verbindung endet gleich danach)
    conn.get_input_focus()
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    conn.flush().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icons() {
        let imgs = images();
        let sizes: Vec<u32> = imgs.iter().map(|i| i.size).collect();
        assert_eq!(sizes, [32, 64, 128]);
        for i in &imgs {
            assert_eq!(i.rgba.len(), (i.size * i.size * 4) as usize);
        }
        let data = net_wm_icon();
        assert_eq!(data.len(), 6 + 32 * 32 + 64 * 64 + 128 * 128);
        assert_eq!(&data[..2], &[32, 32]);
        // Ecke durchsichtig, Mitte des Rahmens oben deckend orange (#f56029)
        assert_eq!(data[2] >> 24, 0);
        let top_mid = data[2 + 16];
        assert_eq!(top_mid >> 24, 0xff, "{top_mid:08x}");
    }

    /// F5b: der Skin-Editor hat ein eigenes Fensterbild (gleiche Größen, anderer Inhalt).
    #[test]
    fn editor_icons_differ() {
        let ed = images_of(App::SkinEditor);
        let pl = images_of(App::Player);
        assert_eq!(ed.iter().map(|i| i.size).collect::<Vec<_>>(), [32, 64, 128]);
        for (e, p) in ed.iter().zip(&pl) {
            assert_eq!(e.rgba.len(), p.rgba.len());
            assert_ne!(e.rgba, p.rgba, "{} px gleich", e.size);
            // Ecke durchsichtig, Inhalt vorhanden
            assert_eq!(e.rgba[3], 0);
            assert!(
                e.rgba.chunks(4).filter(|px| px[3] > 128).count() > (e.size * e.size / 10) as usize
            );
        }
        assert_eq!(app(), App::Player, "Vorgabe");
        assert_eq!(app_id(), APP_ID);
        // S12: PNG-Dateien und Fensterbild
        let f = png_files();
        assert_eq!(f.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [32, 64, 128]);
        assert!(f.iter().all(|(_, b)| b.starts_with(b"\x89PNG")));
        assert!(window_icon().is_some());
    }
}
