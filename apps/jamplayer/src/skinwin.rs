//! Skin-Oberfläche (Testversion T1): Das Hauptformular `AIMPMainForm` eines Skins erscheint als
//! randloses Fenster, mit angedockten Formularen wie bei `skin-render`. Noch ohne Eingabe,
//! Live-Werte und Audio (T2–T5).

use std::path::Path;

use jam_render::window::{self, WindowContent};
use jam_render::Surface;
use jam_skin_engine::Form;
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::{read_skin, Skin};

/// Name des Hauptformulars.
pub const MAIN_FORM: &str = "AIMPMainForm";

/// Liest eine Skin-Datei und wandelt sie in das ACS5-Modell um (wie `skin-render`). Warnungen
/// der Umwandlung kommen zurück.
pub fn load_skin(data: &[u8]) -> Result<(Skin, Vec<String>), String> {
    let loaded = read_skin(data).map_err(|e| e.to_string())?;
    let m = migrate_skin(&loaded.skin).map_err(|e| e.to_string())?;
    let warnings = m.warnings.iter().map(|w| w.to_string()).collect();
    Ok((m.skin, warnings))
}

/// Inhalt eines Formularfensters.
pub struct FormWindow {
    form: Form,
    title: String,
}

impl FormWindow {
    /// Lädt das Formular `name` aus einem (umgewandelten) Skin. `title` ist der Fenstertitel.
    pub fn load(skin: &Skin, name: &str, title: String) -> Result<Self, String> {
        let form = Form::load(skin, name).map_err(|e| e.to_string())?;
        Ok(FormWindow { form, title })
    }

    /// Hinweise der Engine beim Laden.
    pub fn warnings(&self) -> &[String] {
        self.form.warnings()
    }

    /// Rahmen in der Größe `size`, wie ihn das Fenster an softbuffer übergibt
    /// ([`window`]: `render` → `Surface::to_frame`, bei gleicher Fenstergröße unverändert).
    #[cfg(test)]
    pub fn frame(&mut self, size: (u32, u32)) -> Option<Vec<u32>> {
        self.render(size).map(|s| s.to_frame())
    }
}

impl WindowContent for FormWindow {
    fn title(&self) -> String {
        self.title.clone()
    }

    fn initial_size(&self) -> (u32, u32) {
        self.form.initial_size()
    }

    fn min_size(&self) -> (u32, u32) {
        self.form.min_size()
    }

    fn max_size(&self) -> (Option<u32>, Option<u32>) {
        self.form.max_size()
    }

    fn render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.form.layout(size);
        let mut s = Surface::new(size.0, size.1)?;
        self.form.render(&mut s);
        Some(s)
    }
}

/// `jamplayer --skin <datei>`: Fenster öffnen, bis es geschlossen wird.
pub fn run(path: &Path) -> Result<(), String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (skin, warnings) = load_skin(&data).map_err(|e| format!("{}: {e}", path.display()))?;
    for w in warnings {
        eprintln!("Warnung (Umwandlung): {w}");
    }
    let name = skin
        .info
        .as_ref()
        .map(|i| i.name.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
    let content = FormWindow::load(&skin, MAIN_FORM, format!("JamPlayer – {name}"))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    for w in content.warnings() {
        eprintln!("Warnung: {w}");
    }
    window::run(content).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testskin;
    use jam_render::decode_png;

    /// Der an softbuffer übergebene Rahmen ist pixelgleich zur Ausgabe von `skin-render`
    /// (Datei lesen, umwandeln, Formular laden, Anfangsgröße, Layout, Zeichnen, PNG).
    #[test]
    fn frame_matches_skin_render() {
        let file = testskin::acs5();
        // wie skin-render
        let skin = migrate_skin(&read_skin(&file).unwrap().skin).unwrap().skin;
        let mut form = Form::load(&skin, MAIN_FORM).unwrap();
        let size = form.initial_size();
        assert_eq!(size, testskin::SIZE);
        form.layout(size);
        let mut s = Surface::new(size.0, size.1).unwrap();
        form.render(&mut s);
        let png = decode_png(&s.to_png().unwrap()).unwrap();

        // Fensterpfad
        let (skin2, warnings) = load_skin(&file).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let mut win = FormWindow::load(&skin2, MAIN_FORM, "t".into()).unwrap();
        assert_eq!(win.initial_size(), size);
        let frame = win.frame(size).unwrap();
        assert_eq!(frame.len(), (size.0 * size.1) as usize);
        // Rahmen = vormultiplizierte Pixel von skin-render …
        assert_eq!(frame, s.to_frame());
        // … und nach Rückrechnung gleich dem PNG.
        let back = Surface::from_data(
            size.0,
            size.1,
            frame.iter().flat_map(|p| p.to_le_bytes()).collect(),
        )
        .unwrap();
        assert_eq!((png.width, png.height), size);
        assert_eq!(back.to_rgba(), png.data);
        // Stichproben: durchsichtig, halbdurchsichtig, grau, Knopf, eingebettete Playlist
        let at = |x: u32, y: u32| frame[(y * size.0 + x) as usize];
        assert_eq!(at(2, 2), 0);
        assert_eq!(at(12, 2), 0x8064_0000);
        assert_eq!(at(60, 40), 0xFF80_8080);
        assert_eq!(at(35, 15), 0xFF00_A000);
        assert_eq!(at(60, 54), 0xFF00_00FF);
    }

    /// Größenänderung: neues Layout in der neuen Größe; begrenzt auf Mindestgröße.
    #[test]
    fn resize_relayouts() {
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let big = win.frame((200, 150)).unwrap();
        assert_eq!(big.len(), 200 * 150);
        // Playlist füllt den Rest bis unten rechts
        assert_eq!(big[149 * 200 + 199], 0xFF00_00FF);
        let min = win.min_size();
        assert_eq!(
            window::clamp_size((10, 10), min, win.max_size()),
            (min.0.max(1), min.1.max(1))
        );
    }
}
