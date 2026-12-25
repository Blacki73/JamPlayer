//! Rastert die Symbole `packaging/common/icons/<APP-ID>.svg` (Player und seit F5b Skin-Editor,
//! Rückfrage 375) in die PNG-Größen unter `packaging/common/icons/hicolor/<N>x<N>/apps/` (U1):
//! 32/64/128 für das Fensterbild zur Laufzeit (`_NET_WM_ICON`, in jam-render eingebettet),
//! 64/128/256 für .deb und AppImage.
//!
//! Dazu das Logo `assets/JAMPlayer-Logo.svg` als `<ICONS-ORDNER>/jamplayer-logo.png` mit
//! [`LOGO_HEIGHT`] Pixeln Höhe (Seite „Über“ der Einstellungen, scharf bis 300 %; BUG-080).
//!
//! Aufruf (`make icons`): `jam-icons [ICONS-ORDNER]`. Der Test `committed_pngs_are_current`
//! prüft, dass die eingecheckten Dateien zum SVG passen.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use resvg::{tiny_skia, usvg};

/// Kennungen der Anwendungen (Dateinamen ohne Endung): Player, Skin-Editor.
pub const APP_IDS: [&str; 2] = [
    "io.github.blacki73.JamPlayer",
    "io.github.blacki73.JamPlayer.SkinEditor",
];
/// Erzeugte Kantenlängen.
pub const SIZES: [u32; 4] = [32, 64, 128, 256];
/// Höhe des Logos in Pixeln (64 logische Pixel bei 300 %).
pub const LOGO_HEIGHT: u32 = 192;

/// Logo-SVG relativ zum Symbol-Ordner.
pub fn logo_svg(icons: &Path) -> PathBuf {
    icons.join("../../../assets/JAMPlayer-Logo.svg")
}

/// PNG-Datei des Logos unter `icons`.
pub fn logo_png(icons: &Path) -> PathBuf {
    icons.join("jamplayer-logo.png")
}

/// Rastert das SVG auf die Höhe `h` (Breite nach Seitenverhältnis): (Breite, RGBA ohne
/// Vormultiplikation).
pub fn render_height(svg: &[u8], h: u32) -> Result<(u32, Vec<u8>), String> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = h as f32 / size.height();
    let w = (size.width() * scale).ceil() as u32;
    let mut pix = tiny_skia::Pixmap::new(w, h).ok_or("Größe 0")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    let rgba = pix
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Ok((w, rgba))
}

/// Rastert das SVG quadratisch auf `n`×`n` (zentriert, Seitenverhältnis erhalten); RGBA ohne
/// Vormultiplikation.
pub fn render(svg: &[u8], n: u32) -> Result<Vec<u8>, String> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).map_err(|e| e.to_string())?;
    let mut pix = tiny_skia::Pixmap::new(n, n).ok_or("Größe 0")?;
    let size = tree.size();
    let scale = n as f32 / size.width().max(size.height());
    let dx = (n as f32 - size.width() * scale) / 2.0;
    let dy = (n as f32 - size.height() * scale) / 2.0;
    let t = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, t, &mut pix.as_mut());
    Ok(pix
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect())
}

/// PNG aus RGBA.
pub fn encode(rgba: &[u8], n: u32) -> Result<Vec<u8>, String> {
    encode_rect(rgba, n, n)
}

/// PNG aus RGBA der Größe `w`×`h`.
pub fn encode_rect(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(rgba).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Pfad der PNG-Datei von `id` für `n` unter `icons`.
pub fn png_path(icons: &Path, id: &str, n: u32) -> PathBuf {
    icons.join(format!("hicolor/{n}x{n}/apps/{id}.png"))
}

fn run(icons: &Path) -> Result<(), String> {
    for id in APP_IDS {
        let svg_path = icons.join(format!("{id}.svg"));
        let svg = std::fs::read(&svg_path).map_err(|e| format!("{}: {e}", svg_path.display()))?;
        for n in SIZES {
            let png = encode(&render(&svg, n)?, n)?;
            let p = png_path(icons, id, n);
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::write(&p, png).map_err(|e| format!("{}: {e}", p.display()))?;
            println!("{}", p.display());
        }
    }
    let svg_path = logo_svg(icons);
    let svg = std::fs::read(&svg_path).map_err(|e| format!("{}: {e}", svg_path.display()))?;
    let (w, rgba) = render_height(&svg, LOGO_HEIGHT)?;
    let p = logo_png(icons);
    std::fs::write(&p, encode_rect(&rgba, w, LOGO_HEIGHT)?)
        .map_err(|e| format!("{}: {e}", p.display()))?;
    println!("{}", p.display());
    Ok(())
}

fn main() -> ExitCode {
    let icons = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("packaging/common/icons"));
    match run(&icons) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Fehler: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icons() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/common/icons")
    }

    fn decode(path: &Path) -> (u32, Vec<u8>) {
        let (w, h, buf) = decode_rect(path);
        assert_eq!(w, h);
        (w, buf)
    }

    fn decode_rect(path: &Path) -> (u32, u32, Vec<u8>) {
        let dec = png::Decoder::new(std::fs::File::open(path).unwrap());
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        buf.truncate(info.buffer_size());
        (info.width, info.height, buf)
    }

    /// BUG-080: Das eingecheckte Logo entspricht dem SVG (sonst `make icons`).
    #[test]
    fn committed_logo_is_current() {
        let svg = std::fs::read(logo_svg(&icons())).unwrap();
        let (w, h, got) = decode_rect(&logo_png(&icons()));
        let (want_w, want) = render_height(&svg, LOGO_HEIGHT).unwrap();
        assert_eq!((w, h), (want_w, LOGO_HEIGHT));
        assert!(got == want, "Logo veraltet: make icons");
        assert!(got.chunks(4).filter(|p| p[3] > 128).count() > 1000);
    }

    /// Die eingecheckten PNGs beider Symbole entsprechen den SVGs (sonst `make icons`).
    #[test]
    fn committed_pngs_are_current() {
        for id in APP_IDS {
            let svg = std::fs::read(icons().join(format!("{id}.svg"))).unwrap();
            for n in SIZES {
                let (w, got) = decode(&png_path(&icons(), id, n));
                assert_eq!(w, n);
                let want = render(&svg, n).unwrap();
                let diff = got.iter().zip(&want).filter(|(a, b)| a != b).count();
                assert_eq!(diff, 0, "{id} {n}×{n} veraltet: make icons");
            }
        }
    }

    /// Die Symbole sind sichtbar (Ecken durchsichtig, Mitte nicht leer) und verschieden.
    #[test]
    fn rendering_has_content() {
        let mut all = Vec::new();
        for id in APP_IDS {
            let svg = std::fs::read(icons().join(format!("{id}.svg"))).unwrap();
            let px = render(&svg, 64).unwrap();
            assert_eq!(px.len(), 64 * 64 * 4);
            assert_eq!(px[3], 0, "{id}: Ecke oben links durchsichtig");
            let opaque = px.chunks(4).filter(|p| p[3] > 128).count();
            assert!(opaque > 300, "{id}: {opaque} deckende Pixel");
            all.push(px);
        }
        assert_ne!(all[0], all[1], "Editor-Symbol gleich dem Player-Symbol");
    }
}
