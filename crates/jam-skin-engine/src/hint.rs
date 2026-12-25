//! Gehintete Vorschübe für das Textmaß (`skin-text.md` §5.1 v0.8): Vorschub der
//! Outline-Glyphe nach Ausführung der TrueType-Hinting-Programme bei ppem, auf ganze Pixel.
//! Umgesetzt mit `skrifa` (reines Rust). Referenz ist FreeType 2.12 mit Standard-Ladeflags und
//! `FT_LOAD_NO_BITMAP` (Antwort 70): Die Engine wird wie dort gewählt (`AutoFallback`), d. h.
//! Schriften ohne Glyph-Instruktionen (z. B. Tahoma aus `fonts-wine`) laufen über den
//! Autohinter, Ziel „glatt, normal“. Nur so stimmen die Referenzwerte (Tahoma Bold ppem 10:
//! `:` = 3, ppem 9: `g` = 5); der reine Interpreter liefert dort den gerundeten linearen
//! Vorschub (4 bzw. 6). Je Glyphe auf ganze Pixel gerundet.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{
    DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target,
};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// N5 (BUG-085): Schlüssel einer Schrift bei einer Größe für die Zwischenspeicher: Lage und
/// Länge der Daten, Prüfsumme über den Kopf (Tabellenverzeichnis mit Prüfsummen, damit eine
/// wiederverwendete Adresse nicht als dieselbe Schrift gilt), Index, ppem, Ziel.
type FontKey = (usize, usize, u64, u32, u32, bool);

fn font_key(data: &[u8], index: u32, ppem: u32, flag: bool) -> FontKey {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data[..data.len().min(1024)].hash(&mut h);
    (
        data.as_ptr() as usize,
        data.len(),
        h.finish(),
        index,
        ppem,
        flag,
    )
}

/// Zwischenspeicher je Schrift und Größe: `None` = Schrift lässt sich nicht hinten, sonst
/// Ergebnis je Glyphe. Das Anlegen einer `HintingInstance` (beim Autohinter mit Analyse der
/// Schrift) kostete bei jedem Textmaß Millisekunden; jetzt einmal je Schrift, Größe und Glyphe.
type GlyphMap<T> = HashMap<u16, Option<T>>;
struct Cache<T>(OnceLock<Mutex<HashMap<FontKey, Option<GlyphMap<T>>>>>);

impl<T: Clone> Cache<T> {
    const fn new() -> Self {
        Cache(OnceLock::new())
    }

    fn get(
        &self,
        key: FontKey,
        gids: &[u16],
        compute: impl FnOnce(&[u16]) -> Option<Vec<Option<T>>>,
    ) -> Option<Vec<Option<T>>> {
        let mut map = self
            .0
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if map.len() > 256 && !map.contains_key(&key) {
            map.clear();
        }
        let missing: Vec<u16> = match map.get(&key) {
            Some(None) => return None,
            Some(Some(m)) => {
                let mut v: Vec<u16> = gids
                    .iter()
                    .copied()
                    .filter(|g| !m.contains_key(g))
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            None => {
                let mut v = gids.to_vec();
                v.sort_unstable();
                v.dedup();
                v
            }
        };
        if !missing.is_empty() || !map.contains_key(&key) {
            match compute(&missing) {
                None => {
                    map.insert(key, None);
                    return None;
                }
                Some(vals) => {
                    let m = map.entry(key).or_insert_with(|| Some(HashMap::new()));
                    if let Some(m) = m.as_mut() {
                        m.extend(missing.iter().copied().zip(vals));
                    }
                }
            }
        }
        let m = map.get(&key)?.as_ref()?;
        Some(gids.iter().map(|g| m.get(g).cloned().flatten()).collect())
    }
}

static ADVANCES: Cache<i32> = Cache::new();
static FITTED: Cache<Vec<Seg>> = Cache::new();

struct NullPen;

impl OutlinePen for NullPen {
    fn move_to(&mut self, _: f32, _: f32) {}
    fn line_to(&mut self, _: f32, _: f32) {}
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {}
}

/// Gehintete Vorschübe der Glyphen `gids` bei `ppem`; `None` für die ganze Schrift, wenn sie
/// sich nicht hinten lässt, bzw. je Glyphe, wenn diese nicht lesbar ist (dann gilt jeweils der
/// gerundete lineare Vorschub, Rückfrage 70 b).
pub(crate) fn hinted_advances(
    data: &[u8],
    index: u32,
    ppem: u32,
    gids: &[u16],
    mono: bool,
) -> Option<Vec<Option<i32>>> {
    ADVANCES.get(font_key(data, index, ppem, mono), gids, |g| {
        hinted_advances_uncached(data, index, ppem, g, mono)
    })
}

fn hinted_advances_uncached(
    data: &[u8],
    index: u32,
    ppem: u32,
    gids: &[u16],
    mono: bool,
) -> Option<Vec<Option<i32>>> {
    let font = FontRef::from_index(data, index).ok()?;
    let outlines = font.outline_glyphs();
    // Schriften mit eigenen Instruktionen, die laut `gasp` einfarbig gezeichnet werden:
    // Interpreter mit Ziel „einfarbig“ (volles waagerechtes Hinting, `skin-text.md` §2.2 v0.16,
    // z. B. Liberation Sans ppem 11 `HHxgp|ÄW` = 52). Sonst, und ohne Instruktionen (Tahoma aus
    // `fonts-wine`, Autohinter), Ziel „glatt, normal“ wie bisher (Antwort 70)
    // [UNBESTÄTIGT, Rückfrage 113]
    let target = if mono && outlines.prefer_interpreter() {
        Target::Mono
    } else {
        Target::default()
    };
    let options = HintingOptions {
        engine: Engine::AutoFallback,
        target,
    };
    let instance = HintingInstance::new(
        &outlines,
        Size::new(ppem as f32),
        LocationRef::default(),
        options,
    )
    .ok()?;
    Some(
        gids.iter()
            .map(|&g| {
                let glyph = outlines.get(GlyphId::new(u32::from(g)))?;
                let m = glyph
                    .draw(DrawSettings::hinted(&instance, false), &mut NullPen)
                    .ok()?;
                Some(m.advance_width?.round() as i32)
            })
            .collect(),
    )
}

/// Ein Schritt einer Kontur in Pixeln (y nach oben, Ursprung auf der Grundlinie).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Default)]
struct RecPen(Vec<Seg>);

impl OutlinePen for RecPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Seg::Move(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Seg::Line(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.push(Seg::Quad(x1, y1, x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.push(Seg::Cubic(x1, y1, x2, y2, x, y));
    }
    fn close(&mut self) {
        self.0.push(Seg::Close);
    }
}

/// Senkrecht am Pixelraster ausgerichtete Konturen der Glyphen `gids` bei `ppem`
/// (`skin-text.md` §6 v0.19): nur für Schriften **ohne** Hinting-Instruktionen (weder `fpgm`
/// noch `prep` noch Glyphen-Instruktionen). Verfahren: Autohinter, Ziel „glatt, leicht“
/// (nur senkrecht, waagerechte Lage und Vorschübe unverändert) [UNBESTÄTIGT: Verfahren].
/// `None` für Schriften mit Instruktionen oder wenn sich die Schrift nicht hinten lässt; je
/// Glyphe `None`, wenn sie nicht lesbar ist (dann ungehintet).
pub(crate) fn grid_fitted_outlines(
    data: &[u8],
    index: u32,
    ppem: u32,
    gids: &[u16],
) -> Option<Vec<Option<Vec<Seg>>>> {
    FITTED.get(font_key(data, index, ppem, false), gids, |g| {
        grid_fitted_outlines_uncached(data, index, ppem, g)
    })
}

fn grid_fitted_outlines_uncached(
    data: &[u8],
    index: u32,
    ppem: u32,
    gids: &[u16],
) -> Option<Vec<Option<Vec<Seg>>>> {
    let font = FontRef::from_index(data, index).ok()?;
    let outlines = font.outline_glyphs();
    if outlines.prefer_interpreter() {
        return None;
    }
    let options = HintingOptions {
        engine: Engine::Auto(None),
        target: Target::Smooth {
            mode: SmoothMode::Light,
            symmetric_rendering: true,
            preserve_linear_metrics: true,
        },
    };
    let instance = HintingInstance::new(
        &outlines,
        Size::new(ppem as f32),
        LocationRef::default(),
        options,
    )
    .ok()?;
    Some(
        gids.iter()
            .map(|&g| {
                let glyph = outlines.get(GlyphId::new(u32::from(g)))?;
                let mut pen = RecPen::default();
                glyph
                    .draw(DrawSettings::hinted(&instance, false), &mut pen)
                    .ok()?;
                Some(pen.0)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::hinted_advances;
    use skrifa::{FontRef, MetadataProvider};

    /// Gehintete Vorschübe je Zeichen (gid über `cmap`); `None`, wenn die Schrift fehlt.
    fn advances(path: &str, ppem: u32, text: &str) -> Option<Vec<i32>> {
        let Ok(data) = std::fs::read(path) else {
            eprintln!("übersprungen: {path} fehlt");
            return None;
        };
        let font = FontRef::new(&data).unwrap();
        let cmap = font.charmap();
        let gids: Vec<u16> = text
            .chars()
            .map(|c| cmap.map(c).unwrap().to_u32() as u16)
            .collect();
        let v = hinted_advances(&data, 0, ppem, &gids, false).unwrap();
        Some(v.into_iter().map(Option::unwrap).collect())
    }

    /// N5 (BUG-085): Zwischengespeicherte Vorschübe und Konturen sind dieselben wie frisch
    /// berechnete, auch in anderer Reihenfolge, mit Wiederholungen und für zwei Schriften.
    #[test]
    fn caches_match_uncached() {
        let regular = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
        let bold = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf";
        let (Ok(a), Ok(b)) = (std::fs::read(regular), std::fs::read(bold)) else {
            eprintln!("übersprungen: DejaVu fehlt");
            return;
        };
        for data in [&a, &b] {
            for ppem in [9, 12, 16] {
                for mono in [false, true] {
                    let gids: Vec<u16> = vec![36, 37, 68, 36, 3, 90, 68];
                    let fresh = super::hinted_advances_uncached(data, 0, ppem, &gids, mono);
                    let first = hinted_advances(data, 0, ppem, &gids[..3], mono);
                    let cached = hinted_advances(data, 0, ppem, &gids, mono);
                    assert_eq!(first.as_deref(), fresh.as_ref().map(|v| &v[..3]));
                    assert_eq!(cached, fresh, "ppem {ppem} mono {mono}");
                }
                let gids = [36u16, 75, 36];
                assert_eq!(
                    super::grid_fitted_outlines(data, 0, ppem, &gids),
                    super::grid_fitted_outlines_uncached(data, 0, ppem, &gids)
                );
            }
        }
    }

    /// Referenzwerte aus Antwort 70 (FreeType 2.12, `FT_LOAD_NO_BITMAP`, Tahoma Bold) und
    /// `skin-text.md` §5.1 (Tahoma ppem 12: „i“ 3, „W“ 11).
    #[test]
    fn reference_advances_tahoma() {
        let bold = "/usr/share/wine/fonts/tahomabd.ttf";
        let chars = "0:HxgpAW|";
        if let Some(v) = advances(bold, 9, chars) {
            assert_eq!(v, [6, 3, 7, 5, 5, 6, 6, 9, 6], "ppem 9");
        }
        if let Some(v) = advances(bold, 10, chars) {
            assert_eq!(v, [6, 3, 8, 6, 6, 6, 7, 10, 6], "ppem 10");
        }
        // „00:00:00“ fett ppem 10 = 42, „HHxgp|AW“ = 57 bzw. 51 bei ppem 9
        if let Some(v) = advances(bold, 10, "00:00:00") {
            assert_eq!(v.iter().sum::<i32>(), 42);
        }
        if let Some(v) = advances(bold, 10, "HHxgp|AW") {
            assert_eq!(v.iter().sum::<i32>(), 57);
        }
        if let Some(v) = advances(bold, 9, "HHxgp|AW") {
            assert_eq!(v.iter().sum::<i32>(), 51);
        }
        if let Some(v) = advances("/usr/share/wine/fonts/tahoma.ttf", 12, "iW") {
            assert_eq!(v, [3, 11]);
        }
    }
}
