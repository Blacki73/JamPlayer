//! Textausgabe (`docs/spec/skin-text.md` v0.1): Schriftsuche (§3), Größe in Windows-Semantik
//! (§4), Lage im Textrechteck (§5), Rastern mit Graustufen-Glättung nach `gasp`, fett, kursiv,
//! Unter-/Durchstreichen und Schatten (§6), Sprachtabellen für `@Lng:N;` (§1.1).
//!
//! Gelesen werden TrueType/OpenType-Dateien mit `ttf-parser`, gerastert wird mit
//! `ab_glyph_rasterizer` (beide reines Rust). Hinting wie GDI wird nicht nachgebildet (§6, §7).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ab_glyph_rasterizer::{point, Point, Rasterizer};
use jam_render::Rect;
use jam_skin_format::xml::Element;
use jam_skin_format::{strip_extension, ResourceKind, Skin};

use crate::{hint, sbit};
use ttf_parser::{name_id, Face, OutlineBuilder, Tag};

/// Vorgabeschrift, wenn Name oder Höhe fehlen (§2 [UNBESTÄTIGT]).
pub const DEFAULT_FONT_NAME: &str = "Liberation Sans";
/// Vorgabehöhe (§2 [UNBESTÄTIGT]).
pub const DEFAULT_FONT_HEIGHT: i32 = -11;
/// Verzeichnis der Wine-Schriften (`fonts-wine`) für die Ersatztabelle (§3).
pub const WINE_FONT_DIR: &str = "/usr/share/wine/fonts";
/// Neigung für künstlich kursive Schrift (Anteil der Höhe) [UNBESTÄTIGT].
const SYNTHETIC_SLANT: f32 = 0.2;

/// Eine Schrift (Datei und Index in einer Sammlung) mit ihren Merkmalen.
#[derive(Debug, Clone)]
pub struct FontFile {
    data: Arc<Vec<u8>>,
    index: u32,
    /// Familienname (`name` ID 16, sonst ID 1), klein geschrieben.
    pub family: String,
    /// Fetter Schnitt.
    pub bold: bool,
    /// Kursiver Schnitt.
    pub italic: bool,
    /// Herkunft (Ressourcenname oder Pfad), für Hinweise und Tests.
    pub origin: String,
}

impl FontFile {
    fn face(&self) -> Option<Face<'_>> {
        Face::parse(&self.data, self.index).ok()
    }
}

/// Liest alle Schriften einer Datei (auch Sammlungen).
fn faces_of(data: Arc<Vec<u8>>, origin: &str) -> Vec<FontFile> {
    let n = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
    let mut out = Vec::new();
    for index in 0..n {
        let Ok(face) = Face::parse(&data, index) else {
            continue;
        };
        let Some(family) = family_name(&face) else {
            continue;
        };
        out.push(FontFile {
            family: family.to_lowercase(),
            bold: face.is_bold()
                || face
                    .tables()
                    .os2
                    .is_some_and(|o| o.weight().to_number() >= 600),
            italic: face.is_italic(),
            data: data.clone(),
            index,
            origin: origin.to_owned(),
        });
    }
    out
}

/// Familienname: `name` ID 16, sonst ID 1 (§3).
fn family_name(face: &Face<'_>) -> Option<String> {
    let pick = |id: u16| {
        face.names()
            .into_iter()
            .filter(|n| n.name_id == id)
            .find_map(|n| {
                n.to_string().or_else(|| {
                    // Mac-Roman u. Ä.: nur reines ASCII übernehmen
                    n.name
                        .is_ascii()
                        .then(|| String::from_utf8_lossy(n.name).into_owned())
                })
            })
            .filter(|s| !s.trim().is_empty())
    };
    pick(name_id::TYPOGRAPHIC_FAMILY).or_else(|| pick(name_id::FAMILY))
}

/// Inhalt einer Schriftdatei (`None` = nicht lesbar).
type FileData = Option<Arc<Vec<u8>>>;

/// Gelesene Schriftdateien, prozessweit (jede Datei einmal).
fn load_file(path: &Path) -> FileData {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, FileData>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut c = cache.lock().ok()?;
    c.entry(path.to_path_buf())
        .or_insert_with(|| std::fs::read(path).ok().map(Arc::new))
        .clone()
}

/// Umgebungsvariable mit einem zusätzlichen Schriftverzeichnis (zuerst durchsucht): Das
/// AppImage setzt sie auf seine mitgelieferten Schriften (`skin-text.md` §3).
pub const FONT_DIR_ENV: &str = "JAMPLAYER_FONT_DIR";

/// Installierte Schriften (§3 Nr. 2): die üblichen Schriftverzeichnisse, rekursiv. Statt
/// fontconfig werden die Verzeichnisse selbst durchsucht [Rückfrage 60].
fn system_fonts() -> &'static [FontFile] {
    static FONTS: OnceLock<Vec<FontFile>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Some(d) = std::env::var_os(FONT_DIR_ENV).filter(|d| !d.is_empty()) {
            dirs.push(d.into());
        }
        dirs.extend(["/usr/share/fonts".into(), "/usr/local/share/fonts".into()]);
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            dirs.push(home.join(".local/share/fonts"));
            dirs.push(home.join(".fonts"));
        }
        let mut files = Vec::new();
        for d in dirs {
            collect_font_files(&d, &mut files, 0);
        }
        files.sort();
        files
            .iter()
            .filter_map(|p| Some(faces_of(load_file(p)?, &p.to_string_lossy())))
            .flatten()
            .collect()
    })
}

fn collect_font_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_font_files(&p, out, depth + 1);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
            ["ttf", "otf", "ttc", "otc"].contains(&x.to_ascii_lowercase().as_str())
        }) {
            out.push(p);
        }
    }
}

/// Ersatztabelle (§3 Nr. 3): Familie im Skin → Dateien aus `fonts-wine` (normal, fett). Alle
/// übrigen Familien, auch `MS Sans Serif`/`Microsoft Sans Serif` (v0.20), → Liberation Sans.
fn wine_substitute(family: &str) -> Option<&'static [&'static str]> {
    match family {
        "tahoma" => Some(&["tahoma.ttf", "tahomabd.ttf"]),
        _ => None,
    }
}

/// Ergebnis der Schriftsuche.
#[derive(Debug, Clone)]
pub struct FontMatch {
    /// Gewählte Schrift.
    pub file: FontFile,
    /// Fett gewünscht, aber kein fetter Schnitt: künstlich verbreitern.
    pub synthetic_bold: bool,
    /// Kursiv gewünscht, aber kein kursiver Schnitt: künstlich neigen.
    pub synthetic_italic: bool,
}

/// Bester Schnitt einer Familie.
fn pick_style(cands: &[&FontFile], bold: bool, italic: bool) -> Option<FontMatch> {
    let score = |f: &FontFile| u8::from(f.bold == bold) * 2 + u8::from(f.italic == italic);
    let best = cands.iter().max_by_key(|f| score(f))?;
    Some(FontMatch {
        file: (*best).clone(),
        synthetic_bold: bold && !best.bold,
        synthetic_italic: italic && !best.italic,
    })
}

/// Schriften eines Skins (eingebettete, Typ 4) plus Suche nach §3.
#[derive(Debug, Clone, Default)]
pub struct FontDb {
    embedded: Vec<FontFile>,
}

impl FontDb {
    /// Liest die eingebetteten Schriften (Ressourcen vom Typ 4).
    pub fn from_skin(skin: &Skin) -> FontDb {
        let embedded = skin
            .resources
            .iter()
            .filter(|r| r.kind == ResourceKind::Font)
            .flat_map(|r| faces_of(Arc::new(r.data.clone()), &r.name))
            .collect();
        FontDb { embedded }
    }

    /// Eingebettete Schriften.
    pub fn embedded(&self) -> &[FontFile] {
        &self.embedded
    }

    /// Schriftsuche (§3): eingebettet, installiert, Ersatztabelle, Rückfallschrift.
    pub fn find(&self, family: &str, bold: bool, italic: bool) -> Option<FontMatch> {
        self.find_with(family, bold, italic, true)
    }

    /// BUG-117: Gibt es die Schrift `family` selbst (eingebettet, installiert oder über die
    /// Ersatztabelle), nicht nur eine Rückfallschrift?
    pub fn has_family(&self, family: &str, embedded: bool) -> bool {
        let fam = family.trim().to_lowercase();
        (embedded && self.embedded.iter().any(|f| f.family == fam))
            || system_fonts().iter().any(|f| f.family == fam)
            || wine_substitute(&fam).is_some_and(|files| {
                files
                    .iter()
                    .any(|f| Path::new(WINE_FONT_DIR).join(f).exists())
            })
    }

    /// Wie [`FontDb::find`]; mit `embedded = false` ohne Schritt 1 (eingebettete Schriften
    /// werden nicht gefunden, `skin-list-controls.md` v0.10 §2.4).
    pub fn find_with(
        &self,
        family: &str,
        bold: bool,
        italic: bool,
        embedded: bool,
    ) -> Option<FontMatch> {
        let fam = family.trim().to_lowercase();
        let of = |list: &'static [FontFile], name: &str| -> Vec<&'static FontFile> {
            list.iter().filter(|f| f.family == name).collect()
        };
        let emb: Vec<&FontFile> = self
            .embedded
            .iter()
            .filter(|f| embedded && f.family == fam)
            .collect();
        if let Some(m) = pick_style(&emb, bold, italic) {
            return Some(m);
        }
        if let Some(m) = pick_style(&of(system_fonts(), &fam), bold, italic) {
            return Some(m);
        }
        if let Some(files) = wine_substitute(&fam) {
            let faces: Vec<FontFile> = files
                .iter()
                .filter_map(|f| {
                    let p = Path::new(WINE_FONT_DIR).join(f);
                    Some(faces_of(load_file(&p)?, &p.to_string_lossy()))
                })
                .flatten()
                .collect();
            let refs: Vec<&FontFile> = faces.iter().collect();
            if let Some(m) = pick_style(&refs, bold, italic) {
                return Some(m);
            }
        }
        // BUG-120 (`skin-text.md` v0.26): Segoe UI → mitgelieferte Selawik
        if let Some(m) = selawik_for(&fam, bold, italic) {
            return Some(m);
        }
        for fallback in ["liberation sans", "dejavu sans"] {
            if let Some(m) = pick_style(&of(system_fonts(), fallback), bold, italic) {
                return Some(m);
            }
        }
        let any: Vec<&FontFile> = system_fonts().iter().collect();
        pick_style(&any, bold, italic)
    }
}

/// BUG-120 (`skin-text.md` v0.26): Selawik (Microsoft, SIL OFL 1.1, `assets/fonts/selawik`,
/// ins Programm gebunden) als Ersatz für Segoe UI: Light, Semilight, Regular, Semibold, Bold.
const SELAWIK: [(&str, &[u8]); 5] = [
    (
        "selawkl.ttf",
        include_bytes!("../../../assets/fonts/selawik/selawkl.ttf"),
    ),
    (
        "selawksl.ttf",
        include_bytes!("../../../assets/fonts/selawik/selawksl.ttf"),
    ),
    (
        "selawk.ttf",
        include_bytes!("../../../assets/fonts/selawik/selawk.ttf"),
    ),
    (
        "selawksb.ttf",
        include_bytes!("../../../assets/fonts/selawik/selawksb.ttf"),
    ),
    (
        "selawkb.ttf",
        include_bytes!("../../../assets/fonts/selawik/selawkb.ttf"),
    ),
];

/// Selawik-Schnitt für die Familie `fam` (klein) mit `bold`/`italic`; `None` für andere
/// Familien. Gewicht nach dem Familiennamen (Light, Semilight, Semibold, Bold), `fsBold` →
/// Bold; kursiv künstlich (Selawik hat keine Kursiven).
fn selawik_for(fam: &str, bold: bool, italic: bool) -> Option<FontMatch> {
    let k = match fam.trim() {
        "segoe ui light" => 0,
        "segoe ui semilight" => 1,
        "segoe ui" => 2,
        "segoe ui semibold" => 3,
        "segoe ui bold" => 4,
        _ => return None,
    };
    let k = if bold { 4 } else { k };
    static FILES: OnceLock<Vec<Option<FontFile>>> = OnceLock::new();
    let files = FILES.get_or_init(|| {
        SELAWIK
            .iter()
            .map(|(name, data)| faces_of(Arc::new(data.to_vec()), name).into_iter().next())
            .collect()
    });
    let file = files.get(k)?.clone()?;
    Some(FontMatch {
        synthetic_bold: false,
        synthetic_italic: italic && !file.italic,
        file,
    })
}

/// BUG-117 (`skin-text.md` v0.25): Zeichen aus dem privaten Unicode-Bereich
/// (U+E000–U+F8FF, U+F0000–U+10FFFF).
pub fn is_private_use(c: char) -> bool {
    matches!(u32::from(c), 0xE000..=0xF8FF | 0xF_0000..=0x10_FFFF)
}

/// BUG-098 (`skin-text.md` §3 v0.24): Symbolschrift – Symbol-Zeichensatz (`cmap` Windows,
/// Kodierung 0) oder keine Glyphen für `A`–`Z`. Sie bekommt keine Ersatzschrift.
fn is_symbol_font(face: &Face<'_>) -> bool {
    let symbol_cmap = face.tables().cmap.is_some_and(|c| {
        c.subtables
            .into_iter()
            .any(|t| t.platform_id == ttf_parser::PlatformId::Windows && t.encoding_id == 0)
    });
    symbol_cmap || ('A'..='Z').all(|c| face.glyph_index(c).is_none())
}

/// BUG-098 (`skin-text.md` §3 v0.24, Antwort 537): Ersatzschrift für das Zeichen `c` – die
/// erste installierte Schrift, die es hat (zuerst DejaVu Sans, Liberation Sans, Noto Sans,
/// Noto-Symbolschriften, dann die übrigen in Dateireihenfolge, keine Symbolschriften), im
/// passenden Schnitt. `None`: keine hat es – es bleibt die Ersatzglyphe der gewählten
/// Schrift. Ergebnis je Zeichen und Schnitt gemerkt.
fn fallback_font(c: char, bold: bool, italic: bool) -> Option<FontMatch> {
    type Key = (char, bool, bool);
    static CACHE: OnceLock<Mutex<HashMap<Key, Option<FontMatch>>>> = OnceLock::new();
    let key = (c, bold, italic);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return hit;
    }
    const PREFERRED: [&str; 6] = [
        "dejavu sans",
        "liberation sans",
        "noto sans",
        "noto sans symbols",
        "noto sans symbols2",
        "noto sans cjk sc",
    ];
    let fonts = system_fonts();
    let ordered = PREFERRED
        .iter()
        .flat_map(|fam| fonts.iter().filter(move |f| f.family == *fam))
        .chain(
            fonts
                .iter()
                .filter(|f| !PREFERRED.contains(&f.family.as_str())),
        );
    let mut found = None;
    let mut seen = std::collections::HashSet::new();
    for f in ordered {
        if !seen.insert(f.family.as_str()) {
            continue;
        }
        let family: Vec<&FontFile> = fonts.iter().filter(|g| g.family == f.family).collect();
        let Some(m) = pick_style(&family, bold, italic) else {
            continue;
        };
        let ok = m
            .file
            .face()
            .is_some_and(|face| face.glyph_index(c).is_some() && !is_symbol_font(&face));
        if ok {
            found = Some(m);
            break;
        }
    }
    if let Ok(mut m) = cache.lock() {
        m.insert(key, found.clone());
    }
    found
}

/// BUG-098 (§3 v0.24): `text` in Abschnitte zerlegt – `None` = gewählte Schrift, sonst die
/// Ersatzschrift für Zeichenfolgen ohne Glyphe in ihr. Leerraum und Steuerzeichen bleiben in
/// der gewählten Schrift; Symbolschriften bekommen keine Ersatzschrift (ein Abschnitt).
fn fallback_segments(
    m: &FontMatch,
    text: &str,
    bold: bool,
    italic: bool,
) -> Vec<(Option<FontMatch>, String)> {
    let whole = || vec![(None, text.to_string())];
    let Some(face) = m.file.face() else {
        return whole();
    };
    if is_symbol_font(&face) {
        return whole();
    }
    let same = |a: &Option<FontMatch>, b: &Option<FontMatch>| match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.file.origin == b.file.origin && a.file.index == b.file.index,
        _ => false,
    };
    let mut out: Vec<(Option<FontMatch>, String)> = Vec::new();
    for c in text.chars() {
        let font = if c.is_whitespace() || c.is_control() || face.glyph_index(c).is_some() {
            None
        } else {
            fallback_font(c, bold, italic)
        };
        match out.last_mut() {
            Some((f, run)) if same(f, &font) => run.push(c),
            _ => out.push((font, c.to_string())),
        }
    }
    out
}

/// BUG-098: Vorgaben für einen Abschnitt in der Ersatzschrift: Größe (em, ppem) und
/// Grundlinie der gewählten Schrift, Stift am Abschnittsanfang. Ohne Schatten und Beschnitt,
/// Textmaß ohne Zuschlag k (§5.1).
#[derive(Debug, Clone, Copy)]
struct Forced {
    em: f32,
    ppem: u32,
    x0: i32,
    baseline: i32,
}

/// Abdeckungen und Glyphen der Abschnitte zu einer Maske vereinen (BUG-098).
fn merge_masks(parts: Vec<Mask>) -> Mask {
    let mut rect = parts[0].rect;
    for p in &parts[1..] {
        rect = union(rect, p.rect);
    }
    let mut out = Mask::new(rect);
    for p in &parts {
        for ly in 0..p.rect.h {
            for lx in 0..p.rect.w {
                let c = p.cov[(ly * p.rect.w + lx) as usize];
                if c > 0.0 {
                    let (x, y) = (p.rect.x + lx - rect.x, p.rect.y + ly - rect.y);
                    let k = (y * rect.w + x) as usize;
                    out.cov[k] = out.cov[k].max(c);
                }
            }
        }
    }
    // Glyphen für skaliertes Zeichnen: nur, wenn jeder Abschnitt welche hat
    let mut runs = Vec::new();
    for p in parts {
        let Some(r) = p.run else {
            return out;
        };
        runs.push(*r);
    }
    let rebase = |mut r: GlyphRun| {
        let (dx, dy) = ((r.origin.0 - rect.x) as f32, r.origin.1 - rect.y);
        for g in &mut r.glyphs {
            g.1 += dx;
        }
        r.baseline += dy;
        for l in &mut r.lines {
            l.0 += dy;
            l.2 += dx as i32;
        }
        r.origin = (rect.x, rect.y);
        r.clip = Rect::new(0, 0, rect.w, rect.h);
        r
    };
    let mut runs = runs.into_iter().map(rebase);
    if let Some(mut first) = runs.next() {
        first.more = runs.collect();
        out.run = Some(Box::new(first));
    }
    out
}

/// Schattenerweiterung L, T, R, B des Textblocks (§6 v0.6).
fn shadow_extents(style: &TextStyle) -> [i32; 4] {
    style.shadow.map_or([0; 4], |sh| {
        let n = sh.size.max(0);
        match sh.direction {
            ShadowDir::Around => [n; 4],
            ShadowDir::Offset(dx, dy) => [
                (-dx).max(0) * n,
                (-dy).max(0) * n,
                dx.max(0) * n,
                dy.max(0) * n,
            ],
        }
    })
}

/// Metriken einer Schrift in Schrifteinheiten (§4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    /// `head.unitsPerEm`
    pub units_per_em: f32,
    /// `OS/2.usWinAscent`
    pub win_ascent: f32,
    /// `OS/2.usWinDescent`
    pub win_descent: f32,
}

impl FontMetrics {
    fn of(face: &Face<'_>) -> FontMetrics {
        let upem = f32::from(face.units_per_em().max(1));
        let (asc, desc) = match face.tables().os2 {
            Some(o) => (
                f32::from(o.windows_ascender() as u16),
                f32::from((-o.windows_descender()) as u16),
            ),
            None => (f32::from(face.ascender()), -f32::from(face.descender())),
        };
        FontMetrics {
            units_per_em: upem,
            win_ascent: asc,
            win_descent: desc,
        }
    }

    /// Ganzzahlige Pixelgröße ppem (`skin-text.md` §4 v0.9) für Strike-Wahl und Textmaß:
    /// `Height` < 0 → |Height|; `Height` > 0 → die größte ganze Zahl p mit
    /// round(p · (usWinAscent + usWinDescent) / unitsPerEm) ≤ Height (mindestens 1).
    /// Tahoma: 10 → 8, 12 → 10, 15 → 12, 17 → 14, 20 → 16.
    pub fn ppem_for_height(&self, height: i32) -> u32 {
        let height = if height == 0 {
            DEFAULT_FONT_HEIGHT
        } else {
            height
        };
        if height < 0 {
            return height.unsigned_abs().clamp(1, 65535);
        }
        let cell = (self.win_ascent + self.win_descent).max(1.0);
        let fits = |p: u32| (p as f32 * cell / self.units_per_em).round() <= height as f32;
        // Startwert aus em, dann nach oben bzw. unten korrigieren
        let mut p = (self.em_for_height(height).floor() as u32).clamp(1, 65535);
        while p < 65535 && fits(p + 1) {
            p += 1;
        }
        while p > 1 && !fits(p) {
            p -= 1;
        }
        p
    }

    /// Geviertgröße in Pixeln zu `Height` (§4): < 0 = em, > 0 = Zellenhöhe, 0 = Vorgabe.
    pub fn em_for_height(&self, height: i32) -> f32 {
        let height = if height == 0 {
            DEFAULT_FONT_HEIGHT
        } else {
            height
        };
        if height < 0 {
            -height as f32
        } else {
            let cell = (self.win_ascent + self.win_descent).max(1.0);
            height as f32 * self.units_per_em / cell
        }
    }

    /// Aufstieg, Abstieg und Zeilenhöhe in Pixeln bei Geviertgröße `em`.
    pub fn line(&self, em: f32) -> (f32, f32, f32) {
        let s = em / self.units_per_em;
        let (a, d) = (self.win_ascent * s, self.win_descent * s);
        (a, d, a + d)
    }
}

/// Metriken der Schrift einer Suche.
pub fn metrics(m: &FontMatch) -> Option<FontMetrics> {
    Some(FontMetrics::of(&m.file.face()?))
}

/// Waagerechte Ausrichtung (`Alignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    /// `taLeftJustify`
    Left,
    /// `taCenter`
    Center,
    /// `taRightJustify`
    Right,
}

impl HAlign {
    /// Liest `taLeftJustify`/`taCenter`/`taRightJustify`.
    pub fn parse(s: &str) -> Option<HAlign> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("taLeftJustify") {
            Some(HAlign::Left)
        } else if s.eq_ignore_ascii_case("taCenter") {
            Some(HAlign::Center)
        } else if s.eq_ignore_ascii_case("taRightJustify") {
            Some(HAlign::Right)
        } else {
            None
        }
    }
}

/// Senkrechte Ausrichtung (`AlignmentVertical`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    /// `taAlignTop`
    Top,
    /// `taVerticalCenter`
    Center,
    /// `taAlignBottom`
    Bottom,
}

impl VAlign {
    /// Liest `taAlignTop`/`taVerticalCenter`/`taAlignBottom`.
    pub fn parse(s: &str) -> Option<VAlign> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("taAlignTop") {
            Some(VAlign::Top)
        } else if s.eq_ignore_ascii_case("taVerticalCenter") {
            Some(VAlign::Center)
        } else if s.eq_ignore_ascii_case("taAlignBottom") {
            Some(VAlign::Bottom)
        } else {
            None
        }
    }
}

/// Schattenrichtung (`Shadow.Direction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowDir {
    /// `mzClient`: ringsum verbreitert
    Around,
    /// Verschiebung (dx, dy) je Pixel `Size` (`mzTop`, `mzBottom`, `mzLeft`, `mzRight`).
    Offset(i32, i32),
}

impl ShadowDir {
    /// Liest `mzClient`, `mzTop`, `mzBottom`, `mzLeft`, `mzRight`; sonst ringsum
    /// [UNBESTÄTIGT].
    pub fn parse(s: Option<&str>) -> ShadowDir {
        let s = s.unwrap_or("").trim().to_ascii_lowercase();
        match s.as_str() {
            "mztop" => ShadowDir::Offset(0, -1),
            "mzbottom" => ShadowDir::Offset(0, 1),
            "mzleft" => ShadowDir::Offset(-1, 0),
            "mzright" => ShadowDir::Offset(1, 0),
            _ => ShadowDir::Around,
        }
    }
}

/// Schatten (§6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowStyle {
    /// Farbe (ARGB).
    pub color: u32,
    /// `Size` (Vorgabe 1).
    pub size: i32,
    /// `Blur` (Radius).
    pub blur: i32,
    /// Richtung.
    pub direction: ShadowDir,
}

/// Alles, was zum Setzen eines Texts gebraucht wird.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// Familienname.
    pub family: String,
    /// `Height` (Windows-Semantik, §4).
    pub height: i32,
    /// Farbe (ARGB).
    pub color: u32,
    /// fett
    pub bold: bool,
    /// kursiv
    pub italic: bool,
    /// unterstrichen
    pub underline: bool,
    /// durchgestrichen
    pub strikeout: bool,
    /// Schatten
    pub shadow: Option<ShadowStyle>,
    /// waagerecht
    pub halign: HAlign,
    /// senkrecht
    pub valign: VAlign,
    /// Eingebettete Bitmaps erlaubt (§6 v0.5; nicht bei einer Schriftangabe ohne Name, §2.2).
    pub bitmaps: bool,
    /// Einfarbiges Hinting-Ziel erlaubt, wenn `gasp` einfarbig verlangt (§6 v0.17: nur
    /// `TextDisplay`/`TextDisplayEx`; sonst glatt).
    pub mono_hinting: bool,
    /// Schriftsuche mit Schritt 1 (im Skin eingebettete Schriften, §3). `false` für das
    /// `SearchEdit` (`skin-list-controls.md` v0.10 §2.4).
    pub embedded_fonts: bool,
    /// BUG-088: immer geglättet, unabhängig von `gasp` – nur für die eigene Oberfläche
    /// (Skin-Editor), nie für Skin-Texte (die folgen `gasp`, §6).
    pub smooth: bool,
}

/// Abdeckung (0…1) in einem Rechteck mit absoluter Lage.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    /// Lage und Größe.
    pub rect: Rect,
    /// Abdeckung zeilenweise, Länge = B·H.
    pub cov: Vec<f32>,
    /// D3: Glyphen, aus denen die Abdeckung entstand; damit zeichnet [`draw_mask`] in einen
    /// skalierten Puffer in der entstehenden Pixelgröße (`ui-scaling.md` §3.4).
    run: Option<Box<GlyphRun>>,
}

/// D3: gesetzte Glyphen einer Textzeile (Lagen logisch, bezogen auf `origin`).
#[derive(Clone)]
struct GlyphRun {
    data: Arc<Vec<u8>>,
    index: u32,
    /// Konturmaßstab logisch: Pixel je Font-Einheit
    scale: f32,
    /// (Glyphe, Stift) relativ zu `origin`, ungerundet (Vorschub aus `hmtx`)
    glyphs: Vec<(u16, f32)>,
    /// Grundlinie relativ zu `origin`
    baseline: i32,
    /// linke obere Ecke der Maske beim Setzen (absolut)
    origin: (i32, i32),
    slant: f32,
    bold: bool,
    /// BUG-088: geglättet trotz `gasp` ([`TextStyle::smooth`])
    smooth: bool,
    /// Linien (y, Dicke, x, Breite) relativ zu `origin`: Unter-/Durchstreichen
    lines: Vec<(i32, i32, i32, i32)>,
    /// Beschnitt relativ zu `origin`
    clip: Rect,
    /// BUG-098: Abschnitte in Ersatzschriften (gleiche `origin`, gleicher Beschnitt)
    more: Vec<GlyphRun>,
}

impl std::fmt::Debug for GlyphRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GlyphRun")
            .field("glyphs", &self.glyphs.len())
            .finish()
    }
}

impl PartialEq for GlyphRun {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.data, &o.data)
            && self.index == o.index
            && self.scale == o.scale
            && self.glyphs == o.glyphs
            && self.baseline == o.baseline
            && self.origin == o.origin
            && self.lines == o.lines
            && self.clip == o.clip
            && self.more == o.more
    }
}

impl GlyphRun {
    fn clip_abs(&mut self, r: Rect) {
        let rel = Rect::new(r.x - self.origin.0, r.y - self.origin.1, r.w, r.h);
        self.clip = self.clip.intersect(&rel);
        for m in &mut self.more {
            m.clip_abs(r);
        }
    }
}

impl Mask {
    /// Setzt die Abdeckung außerhalb der Spalten [lo, hi) (absolut) auf 0.
    fn clip_columns(&mut self, lo: i32, hi: i32) {
        let w = self.rect.w.max(0) as usize;
        if w == 0 {
            return;
        }
        for row in self.cov.chunks_mut(w) {
            for (x, c) in row.iter_mut().enumerate() {
                let ax = self.rect.x + x as i32;
                if ax < lo || ax >= hi {
                    *c = 0.0;
                }
            }
        }
        if let Some(r) = &mut self.run {
            r.clip_abs(Rect::new(lo, i32::MIN / 4, hi - lo, i32::MAX / 2));
        }
    }

    fn new(rect: Rect) -> Mask {
        let n = (rect.w.max(0) as usize) * (rect.h.max(0) as usize);
        Mask {
            rect,
            cov: vec![0.0; n],
            run: None,
        }
    }

    fn at(&self, x: i32, y: i32) -> f32 {
        let (lx, ly) = (x - self.rect.x, y - self.rect.y);
        if lx < 0 || ly < 0 || lx >= self.rect.w || ly >= self.rect.h {
            0.0
        } else {
            self.cov[(ly * self.rect.w + lx) as usize]
        }
    }

    /// Hüllrechteck der Pixel mit Abdeckung > 0.
    pub fn ink(&self) -> Option<Rect> {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for ly in 0..self.rect.h {
            for lx in 0..self.rect.w {
                if self.cov[(ly * self.rect.w + lx) as usize] > 0.0 {
                    x0 = x0.min(lx);
                    y0 = y0.min(ly);
                    x1 = x1.max(lx);
                    y1 = y1.max(ly);
                }
            }
        }
        (x0 <= x1).then(|| Rect::new(self.rect.x + x0, self.rect.y + y0, x1 - x0 + 1, y1 - y0 + 1))
    }

    /// Alles außerhalb von `r` auf 0 setzen.
    fn clip_to(&mut self, r: &Rect) {
        if let Some(run) = &mut self.run {
            run.clip_abs(*r);
        }
        for ly in 0..self.rect.h {
            for lx in 0..self.rect.w {
                if !r.contains(self.rect.x + lx, self.rect.y + ly) {
                    self.cov[(ly * self.rect.w + lx) as usize] = 0.0;
                }
            }
        }
    }
}

/// Gesetzter Text: Abdeckung von Text und Schatten.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    /// Text.
    pub mask: Mask,
    /// Schatten (unter dem Text).
    pub shadow: Option<(Mask, u32)>,
    /// Textfarbe (ARGB).
    pub color: u32,
    /// Gewählte Schrift (Herkunft).
    pub font_origin: String,
    /// Geviertgröße in Pixeln.
    pub em: f32,
    /// Oberkante der Zeilenbox und Grundlinie (Pixel, absolut).
    pub line_top: i32,
    /// Grundlinie (absolut).
    pub baseline: i32,
    /// Ganz aus eingebetteten Bitmaps gezeichnet (§6 v0.5, `--dump-rects` ` bitmap`).
    pub bitmap: bool,
    /// Stift am Zeilenanfang (absolut, nach Ausrichtung).
    pub pen: i32,
    /// Textmaß M (§5.1 v0.8).
    pub measure: i32,
    /// Summe der Vorschübe beim Zeichnen (§6 v0.13: gehintet bei ppem; künstlich fett +1 je
    /// Zeichen; eingebettete Bitmaps: deren Vorschübe).
    pub advance: i32,
    /// Ganzzahlige Pixelgröße ppem (§4).
    pub ppem: u32,
}

impl TextLayout {
    /// Text und Schatten auf `r` beschneiden.
    pub fn clip_to(&mut self, r: &Rect) {
        self.mask.clip_to(r);
        if let Some((m, _)) = &mut self.shadow {
            m.clip_to(r);
        }
    }

    /// Hüllrechteck der Tinte von Text und Schatten (§7).
    pub fn ink(&self) -> Option<Rect> {
        let a = self.mask.ink();
        let b = self.shadow.as_ref().and_then(|(m, _)| m.ink());
        match (a, b) {
            (Some(a), Some(b)) => Some(union(a, b)),
            (a, b) => a.or(b),
        }
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect::new(
        x,
        y,
        a.right().max(b.right()) - x,
        a.bottom().max(b.bottom()) - y,
    )
}

/// Kontur → Rasterizer mit Skalierung, Verschiebung und optionaler Neigung.
struct Builder<'a> {
    r: &'a mut Rasterizer,
    s: f32,
    ox: f32,
    oy: f32,
    slant: f32,
    start: Point,
    last: Point,
}

impl Builder<'_> {
    fn p(&self, x: f32, y: f32) -> Point {
        let px = x * self.s + y * self.s * self.slant;
        point(self.ox + px, self.oy - y * self.s)
    }
}

impl OutlineBuilder for Builder<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.start = p;
        self.last = p;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.r.draw_line(self.last, p);
        self.last = p;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (c, p) = (self.p(x1, y1), self.p(x, y));
        self.r.draw_quad(self.last, c, p);
        self.last = p;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (c1, c2, p) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.r.draw_cubic(self.last, c1, c2, p);
        self.last = p;
    }
    fn close(&mut self) {
        if self.last != self.start {
            self.r.draw_line(self.last, self.start);
        }
        self.last = self.start;
    }
}

/// Glättung nach `gasp` (§6): `true` = Graustufen. Ohne Tabelle: Graustufen.
pub fn gasp_gray(face: &Face<'_>, ppem: u16) -> bool {
    let Some(t) = face.raw_face().table(Tag::from_bytes(b"gasp")) else {
        return true;
    };
    let rd = |o: usize| t.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let n = rd(2).unwrap_or(0) as usize;
    for k in 0..n {
        let (Some(max), Some(behavior)) = (rd(4 + 4 * k), rd(6 + 4 * k)) else {
            break;
        };
        if ppem <= max {
            return behavior & 0x0002 != 0;
        }
    }
    true
}

/// Textmaß M (§5.1) von `text` mit `style`; `None` ohne Schrift oder bei leerem Text.
pub fn measure(db: &FontDb, style: &TextStyle, text: &str) -> Option<i32> {
    let mut st = style.clone();
    st.halign = HAlign::Left;
    st.valign = VAlign::Top;
    st.shadow = None;
    st.underline = false;
    st.strikeout = false;
    layout_text(
        db,
        &st,
        text,
        Rect::new(0, 0, 1 << 20, 1 << 10),
        Rect::new(0, 0, 0, 0),
    )
    .map(|l| l.measure)
}

/// Gezeichnete Breite von `text` (BUG-024): Summe der Vorschübe beim Zeichnen
/// ([`TextLayout::advance`]), höchstens das Textmaß M, an dem die Zeichnung beschnitten wird.
/// Anders als M (§5.1, für die Ausrichtung im Skin) ohne den Zuschlag k und mit den Vorschüben
/// eingebetteter Bitmaps; für Schreibmarken, Umbruch und Kürzen in eigenen Fenstern.
pub fn drawn_width(db: &FontDb, style: &TextStyle, text: &str) -> Option<i32> {
    let mut st = style.clone();
    st.halign = HAlign::Left;
    st.valign = VAlign::Top;
    st.shadow = None;
    st.underline = false;
    st.strikeout = false;
    layout_text(
        db,
        &st,
        text,
        Rect::new(0, 0, 1 << 20, 1 << 10),
        Rect::new(0, 0, 0, 0),
    )
    .map(|l| l.advance.min(l.measure))
}

/// Setzt `text` einzeilig im Textrechteck `rect` und rastert Text und Schatten (§5, §6).
/// Alles außerhalb von `rect` wird abgeschnitten (§5 Überlauf), der Schatten an `shadow_clip`.
pub fn layout_text(
    db: &FontDb,
    style: &TextStyle,
    text: &str,
    rect: Rect,
    shadow_clip: Rect,
) -> Option<TextLayout> {
    layout_text_in(db, style, text, rect, rect, shadow_clip)
}

/// Zeilenhöhe h (§4/§5: gerundeter Auf- plus Abstieg) der Schrift von `style`.
pub fn line_height(db: &FontDb, style: &TextStyle) -> Option<i32> {
    let m = db.find_with(
        &style.family,
        style.bold,
        style.italic,
        style.embedded_fonts,
    )?;
    let face = m.file.face()?;
    let fm = FontMetrics::of(&face);
    // Zeilenmaße bei ppem (§4 v0.14)
    let (asc, desc, _) = fm.line(fm.ppem_for_height(style.height) as f32);
    Some((asc.round() + desc.round()) as i32)
}

/// Wie [`layout_text`]: Lage nach `rect`, beschnitten aber auf `clip` statt auf `rect`
/// (Registerkarten, `skin-list-controls.md` v0.4 §1.5). `rect` darf leer sein.
pub fn layout_text_in(
    db: &FontDb,
    style: &TextStyle,
    text: &str,
    rect: Rect,
    clip: Rect,
    shadow_clip: Rect,
) -> Option<TextLayout> {
    if text.is_empty() || clip.w <= 0 || clip.h <= 0 {
        return None;
    }
    let m = db.find_with(
        &style.family,
        style.bold,
        style.italic,
        style.embedded_fonts,
    )?;
    // BUG-117 (v0.25): Zeichen des privaten Bereichs nur in der Schrift des Elements selbst,
    // nie in einer Ersatz- oder Rückfallschrift; sonst wird nichts gezeichnet
    let own;
    let text = if text.chars().any(is_private_use) {
        let has = db.has_family(&style.family, style.embedded_fonts);
        let face = m.file.face();
        own = text
            .chars()
            .filter(|&c| {
                !is_private_use(c)
                    || (has && face.as_ref().is_some_and(|f| f.glyph_index(c).is_some()))
            })
            .collect::<String>();
        if own.is_empty() {
            return None;
        }
        own.as_str()
    } else {
        text
    };
    // BUG-098 (§3 v0.24): Zeichenfolgen ohne Glyphe in einer Ersatzschrift
    let segs = fallback_segments(&m, text, style.bold, style.italic);
    if segs.len() == 1 && segs[0].0.is_none() {
        return layout_with(&m, style, text, rect, clip, shadow_clip, None);
    }
    layout_mixed(&m, style, &segs, rect, clip, shadow_clip)
}

/// BUG-098 (§3 v0.24): Text aus Abschnitten in der gewählten Schrift und in Ersatzschriften.
/// Größe, Zeilenbox und Grundlinie der gewählten Schrift; die Abschnitte folgen einander mit
/// ihren Vorschüben; ausgerichtet nach der Summe ihrer Textmaße plus k der gewählten Schrift.
fn layout_mixed(
    m: &FontMatch,
    style: &TextStyle,
    segs: &[(Option<FontMatch>, String)],
    rect: Rect,
    clip: Rect,
    shadow_clip: Rect,
) -> Option<TextLayout> {
    let face = m.file.face()?;
    let fm = FontMetrics::of(&face);
    let em = fm.em_for_height(style.height);
    let ppem = fm.ppem_for_height(style.height);
    let (asc_f, desc_f, _) = fm.line(ppem as f32);
    let (asc, lh) = (asc_f.round(), asc_f.round() + desc_f.round());
    let [ext_l, ext_t, ext_r, ext_b] = shadow_extents(style);
    let block = lh + (ext_t + ext_b) as f32;
    let block_top = match style.valign {
        VAlign::Top => rect.y,
        VAlign::Center => rect.y + ((rect.h as f32 - block) / 2.0).floor() as i32,
        VAlign::Bottom => rect.y + (rect.h as f32 - block).floor() as i32,
    };
    let top = block_top + ext_t;
    let baseline = (top as f32 + asc).round() as i32;
    let open = Rect::new(i32::MIN / 4, i32::MIN / 4, i32::MAX / 2, i32::MAX / 2);
    // Abschnitte ab Stift 0 setzen, dann verschieben
    let mut parts = Vec::new();
    for (font, t) in segs {
        let f = font.as_ref().unwrap_or(m);
        let forced = Forced {
            em,
            ppem,
            x0: 0,
            baseline,
        };
        let l = layout_with(f, style, t, Rect::new(0, 0, 0, 0), open, open, Some(forced))?;
        parts.push((l, font.is_some()));
    }
    let measured: i32 = parts.iter().map(|(l, _)| l.measure).sum();
    let p = ppem as i32;
    let k = if m.file.bold || m.synthetic_bold {
        (p + 1).div_euclid(3)
    } else {
        (p - 1).div_euclid(3)
    };
    let measure = measured + k.max(0);
    let x0 = match style.halign {
        HAlign::Left => rect.x,
        HAlign::Center => rect.x + (rect.w - (measure + ext_l + ext_r)).div_euclid(2) + ext_l,
        HAlign::Right => rect.right() - ext_r - measure,
    };
    let mut pen = x0;
    let mut masks = Vec::new();
    let mut width = 0;
    // Herkunft: Schrift des ersten Abschnitts mit sichtbaren Zeichen
    let mut origin = None;
    let mut bitmap = true;
    for ((l, _), (font, t)) in parts.into_iter().zip(segs) {
        let mut mask = l.mask;
        mask.rect.x += pen;
        if let Some(r) = &mut mask.run {
            r.origin.0 += pen;
        }
        if origin.is_none() && t.chars().any(|c| !c.is_whitespace()) {
            origin = Some(font.as_ref().unwrap_or(m).file.origin.clone());
        }
        bitmap &= l.bitmap;
        pen += l.advance;
        width += l.advance;
        masks.push(mask);
    }
    let mut mask = merge_masks(masks);
    let (cut_lo, cut_hi) = (x0 - ext_l, x0 + measure + ext_r);
    mask.clip_columns(cut_lo, cut_hi);
    let shadow = style.shadow.map(|sh| {
        let mut sm = shadow_mask(&mask, &sh, &shadow_clip);
        sm.clip_columns(cut_lo, cut_hi);
        (sm, sh.color)
    });
    mask.clip_to(&clip);
    Some(TextLayout {
        mask,
        shadow,
        color: style.color,
        font_origin: origin.unwrap_or_else(|| m.file.origin.clone()),
        em,
        line_top: top,
        baseline,
        bitmap,
        pen: x0,
        measure,
        advance: width,
        ppem,
    })
}

/// Setzt `text` in der Schrift `m` (§3–§6); mit `forced` als Abschnitt eines gemischten
/// Textes ([`layout_mixed`], BUG-098).
fn layout_with(
    m: &FontMatch,
    style: &TextStyle,
    text: &str,
    rect: Rect,
    clip: Rect,
    shadow_clip: Rect,
    forced: Option<Forced>,
) -> Option<TextLayout> {
    let face = m.file.face()?;
    let fm = FontMetrics::of(&face);
    let em = forced.map_or_else(|| fm.em_for_height(style.height), |f| f.em);
    // Ganzzahlige Pixelgröße für Strike, Textmaß, Konturen und Zeilenmaße (§4 v0.9/v0.14)
    let ppem = forced.map_or_else(|| fm.ppem_for_height(style.height), |f| f.ppem);
    // Zeilenbox mit ganzzahligem Auf- und Abstieg wie GDI (Rückfrage 62), bei ppem (§4 v0.14)
    let (asc_f, desc_f, _) = fm.line(ppem as f32);
    let (asc, lh) = (asc_f.round(), asc_f.round() + desc_f.round());
    let s = em / fm.units_per_em;
    let extra = i32::from(m.synthetic_bold);
    let hmtx_advance = |g: ttf_parser::GlyphId| {
        (f32::from(face.glyph_hor_advance(g).unwrap_or(0)) * s).round() as i32
    };
    // §3 v0.18: fehlt der Schrift ein Zeichen, gilt ihre Ersatzglyphe 0 (`.notdef`), das
    // Textmaß nutzt deren Vorschub – seit BUG-098 (§3 v0.24) nur bei Symbolschriften oder
    // wenn auch keine Ersatzschrift das Zeichen hat.
    let glyph_of = |c: char| Some(face.glyph_index(c).unwrap_or(ttf_parser::GlyphId(0)));
    // Eingebettete Bitmaps (§6 v0.5): Strike mit ppemY = ppem (§4 v0.9), Bittiefe 1.
    // Nur, wenn jedes Zeichen mit Kontur im Strike steht; Zeichen ohne Kontur (Leerzeichen)
    // ohne Strike-Eintrag rücken nach `hmtx` vor (Rückfrage 64 a). Nicht bei künstlich fett
    // oder kursiv (Rückfrage 64 b).
    let bitmap_glyphs: Option<Vec<Option<sbit::BitGlyph>>> =
        (style.bitmaps && !m.synthetic_bold && !m.synthetic_italic && (1.0..256.0).contains(&em))
            .then(|| sbit::Strike::find(&face, ppem.min(u32::from(u16::MAX)) as u16))
            .flatten()
            .and_then(|st| {
                text.chars()
                    .map(|c| match glyph_of(c) {
                        None => Some(None),
                        Some(g) => match st.glyph(g.0) {
                            Some(b) => Some(Some(b)),
                            None if face.glyph_bounding_box(g).is_none() => Some(None),
                            None => None,
                        },
                    })
                    .collect()
            });
    // Gehintete Vorschübe bei ppem (§5.1 v0.8), je vorhandenem Zeichen
    let gids: Vec<u16> = text
        .chars()
        .filter_map(|c| glyph_of(c).map(|g| g.0))
        .collect();
    // Glättung nach `gasp` bei ppem (§2.2 v0.16, §6); einfarbig gezeichnete Konturen mit
    // einfarbig gehinteten Vorschüben (Rückfrage 113)
    let gray = style.smooth || gasp_gray(&face, ppem.min(65535) as u16);
    let hinted = hint::hinted_advances(
        &m.file.data,
        m.file.index,
        ppem,
        &gids,
        !gray && style.mono_hinting,
    );
    // Konturen (§6 v0.13): bei ppem gezeichnet, Vorschub gehintet (ohne Hinting: hmtx bei
    // ppem gerundet [UNBESTÄTIGT, Rückfrage 102]); künstlich fett weiter +1 je Zeichen
    let s_outline = ppem as f32 / fm.units_per_em;
    let ppem_advance = |k: usize, g: ttf_parser::GlyphId| {
        hinted.as_ref().and_then(|h| h[k]).unwrap_or_else(|| {
            (f32::from(face.glyph_hor_advance(g).unwrap_or(0)) * s_outline).round() as i32
        })
    };
    // Glyphen und Vorschübe (ganze Pixel wie GDI, ohne Unterschneidung) [UNBESTÄTIGT]
    let mut gk = 0usize;
    let glyphs: Vec<(Option<ttf_parser::GlyphId>, i32)> = text
        .chars()
        .enumerate()
        .map(|(k, c)| match glyph_of(c) {
            Some(g) => {
                let hk = gk;
                gk += 1;
                match bitmap_glyphs.as_ref().and_then(|b| b[k].as_ref()) {
                    Some(b) => (Some(g), b.advance),
                    None if bitmap_glyphs.is_some() => (Some(g), hmtx_advance(g)),
                    None => (Some(g), ppem_advance(hk, g) + extra),
                }
            }
            // kommt nicht vor (Ersatzglyphe, §3 v0.18)
            None => (None, 0),
        })
        .collect();
    let width: i32 = glyphs.iter().map(|g| g.1).sum();
    // Textmaß M (§5.1 v0.8): Summe der gehinteten Outline-Vorschübe + k; k aus ppem und
    // Stärke. Ausgerichtet wird nach M, gezeichnet nur in [Stift, Stift + M).
    let measured: i32 = gids
        .iter()
        .enumerate()
        .map(|(k, &g)| {
            hinted
                .as_ref()
                .and_then(|h| h[k])
                .unwrap_or_else(|| hmtx_advance(ttf_parser::GlyphId(g)))
        })
        .sum();
    let p = ppem as i32;
    let k = if m.file.bold || m.synthetic_bold {
        (p + 1).div_euclid(3)
    } else {
        (p - 1).div_euclid(3)
    };
    // Abschnitt eines gemischten Textes: ohne k (das gilt einmal für den ganzen Text)
    let measure = if forced.is_some() {
        measured
    } else {
        measured + k.max(0)
    };
    // Ausrichtung des Blocks aus Zeilenbox und Schatten (§6 v0.6): Der Block ist um den
    // Schattenversatz in dessen Richtung größer (`mzClient`: ringsum um Size); der Text liegt
    // um die Erweiterung links bzw. oben im Block. Waagerecht nur bei mittiger und
    // rechtsbündiger Ausrichtung (Rückfrage 65 b).
    let [ext_l, ext_t, ext_r, ext_b] = if forced.is_some() {
        [0; 4]
    } else {
        shadow_extents(style)
    };
    let x0 = match (forced, style.halign) {
        (Some(f), _) => f.x0,
        (None, HAlign::Left) => rect.x,
        (None, HAlign::Center) => {
            rect.x + (rect.w - (measure + ext_l + ext_r)).div_euclid(2) + ext_l
        }
        (None, HAlign::Right) => rect.right() - ext_r - measure,
    };
    let block = lh + (ext_t + ext_b) as f32;
    let block_top = match style.valign {
        VAlign::Top => rect.y,
        VAlign::Center => rect.y + ((rect.h as f32 - block) / 2.0).floor() as i32,
        VAlign::Bottom => rect.y + (rect.h as f32 - block).floor() as i32,
    };
    let top = block_top + ext_t;
    let baseline = (top as f32 + asc).round() as i32;
    // BUG-098: Abschnitt auf der Grundlinie der gewählten Schrift
    let (top, baseline) = match forced {
        Some(f) => (f.baseline - asc as i32, f.baseline),
        None => (top, baseline),
    };
    let slant = if m.synthetic_italic {
        SYNTHETIC_SLANT
    } else {
        0.0
    };
    let pad = (em * 0.5).ceil() as i32 + 2;
    let mrect = Rect::new(
        x0 - pad,
        top - pad,
        width + 2 * pad + (slant * lh).ceil() as i32,
        lh.ceil() as i32 + 2 * pad,
    );
    let mut r = Rasterizer::new(mrect.w as usize, mrect.h as usize);
    // Schriften ohne Instruktionen: Kontur senkrecht am Pixelraster (§6 v0.19)
    let fitted = if bitmap_glyphs.is_none() {
        hint::grid_fitted_outlines(&m.file.data, m.file.index, ppem, &gids)
    } else {
        None
    };
    let mut pen = x0;
    for (k, (g, adv)) in glyphs
        .iter()
        .enumerate()
        .filter(|_| bitmap_glyphs.is_none())
    {
        if let Some(g) = g {
            let mut b = Builder {
                r: &mut r,
                s: s_outline,
                ox: (pen - mrect.x) as f32,
                oy: (baseline - mrect.y) as f32,
                slant,
                start: point(0.0, 0.0),
                last: point(0.0, 0.0),
            };
            match fitted.as_ref().and_then(|f| f.get(k)?.as_ref()) {
                Some(segs) => {
                    // bereits in Pixeln
                    b.s = 1.0;
                    for seg in segs {
                        match *seg {
                            hint::Seg::Move(x, y) => b.move_to(x, y),
                            hint::Seg::Line(x, y) => b.line_to(x, y),
                            hint::Seg::Quad(x1, y1, x, y) => b.quad_to(x1, y1, x, y),
                            hint::Seg::Cubic(x1, y1, x2, y2, x, y) => {
                                b.curve_to(x1, y1, x2, y2, x, y)
                            }
                            hint::Seg::Close => b.close(),
                        }
                    }
                }
                None => {
                    face.outline_glyph(*g, &mut b);
                }
            }
        }
        pen += adv;
    }
    let mut mask = Mask::new(mrect);
    // D3: Glyphen für das Zeichnen in skalierte Puffer – auch bei eingebetteten Bitmaps,
    // sofern die Schrift Konturen hat (BUG-079); Stiftlagen ungerundet aus `hmtx`
    let has_outlines = face.tables().glyf.is_some() || face.tables().cff.is_some();
    if has_outlines {
        let mut pen = (x0 - mrect.x) as f32;
        let mut list = Vec::with_capacity(glyphs.len());
        for (g, _) in &glyphs {
            if let Some(g) = g {
                list.push((g.0, pen));
                pen +=
                    f32::from(face.glyph_hor_advance(*g).unwrap_or(0)) * s_outline + extra as f32;
            }
        }
        mask.run = Some(Box::new(GlyphRun {
            data: m.file.data.clone(),
            index: m.file.index,
            scale: s_outline,
            glyphs: list,
            baseline: baseline - mrect.y,
            origin: (mrect.x, mrect.y),
            smooth: style.smooth,
            slant,
            bold: m.synthetic_bold,
            lines: Vec::new(),
            clip: Rect::new(0, 0, mrect.w, mrect.h),
            more: Vec::new(),
        }));
    }
    r.for_each_pixel_2d(|x, y, a| {
        let a = a.clamp(0.0, 1.0);
        let v = if gray {
            // Graustufen in 16 Stufen (§6, beobachtet) [UNBESTÄTIGT: Stufung]
            (a * 16.0).round() / 16.0
        } else if a >= 0.5 {
            1.0
        } else {
            0.0
        };
        mask.cov[y as usize * mrect.w as usize + x as usize] = v;
    });
    if let Some(bg) = &bitmap_glyphs {
        // jedes gesetzte Bit ein voll deckendes Pixel, Lage aus bearingX/bearingY
        let mut pen = x0;
        for (b, (_, adv)) in bg.iter().zip(&glyphs) {
            if let Some(b) = b {
                for y in 0..b.h {
                    for x in 0..b.w {
                        if !b.bits[(y * b.w + x) as usize] {
                            continue;
                        }
                        let lx = pen + b.bearing_x + x - mrect.x;
                        let ly = baseline - b.bearing_y + y - mrect.y;
                        if lx >= 0 && ly >= 0 && lx < mrect.w && ly < mrect.h {
                            mask.cov[(ly * mrect.w + lx) as usize] = 1.0;
                        }
                    }
                }
            }
            pen += adv;
        }
    }
    if m.synthetic_bold {
        // künstlich fett: um ein Pixel nach rechts verbreitern (§3 [UNBESTÄTIGT])
        let w = mrect.w as usize;
        for row in mask.cov.chunks_mut(w) {
            for x in (1..w).rev() {
                row[x] = row[x].max(row[x - 1]);
            }
        }
    }
    // Unter- und Durchstreichen [UNBESTÄTIGT]
    let mut line = |pos: f32, thick: f32| {
        let t = (thick * s).round().max(1.0) as i32;
        let y = (baseline as f32 - pos * s).round() as i32;
        if let Some(run) = &mut mask.run {
            run.lines.push((y - mrect.y, t, x0 - mrect.x, width));
        }
        for yy in y..y + t {
            for xx in x0..x0 + width {
                let (lx, ly) = (xx - mrect.x, yy - mrect.y);
                if lx >= 0 && ly >= 0 && lx < mrect.w && ly < mrect.h {
                    mask.cov[(ly * mrect.w + lx) as usize] = 1.0;
                }
            }
        }
    };
    if style.underline {
        let lm = face.underline_metrics();
        let (p, t) = lm.map_or((-fm.units_per_em * 0.1, fm.units_per_em * 0.05), |l| {
            (f32::from(l.position), f32::from(l.thickness))
        });
        line(p, t);
    }
    if style.strikeout {
        let lm = face.strikeout_metrics();
        let (p, t) = lm.map_or((fm.units_per_em * 0.25, fm.units_per_em * 0.05), |l| {
            (f32::from(l.position), f32::from(l.thickness))
        });
        line(p, t);
    }
    // Beschnitt auf den Block aus Text und Schatten, Breite M + Schattenerweiterung
    // (§5.1 v0.8/v0.9: [Stift, Stift + M), mit `ShadowColor` M + 1); Text und Schatten
    let (cut_lo, cut_hi) = (x0 - ext_l, x0 + measure + ext_r);
    if forced.is_none() {
        mask.clip_columns(cut_lo, cut_hi);
    }
    let shadow = style.shadow.filter(|_| forced.is_none()).map(|sh| {
        let mut sm = shadow_mask(&mask, &sh, &shadow_clip);
        sm.clip_columns(cut_lo, cut_hi);
        (sm, sh.color)
    });
    mask.clip_to(&clip);
    Some(TextLayout {
        mask,
        shadow,
        color: style.color,
        font_origin: m.file.origin.clone(),
        em,
        line_top: top,
        baseline,
        bitmap: bitmap_glyphs.is_some(),
        pen: x0,
        measure,
        advance: width,
        ppem,
    })
}

/// Schatten (§6): ringsum verbreitert (`mzClient`) oder verschoben, dann weichgezeichnet.
fn shadow_mask(text: &Mask, sh: &ShadowStyle, clip: &Rect) -> Mask {
    let size = sh.size.max(0);
    let blur = sh.blur.max(0);
    let grow = size + blur;
    let r = Rect::new(
        text.rect.x - grow,
        text.rect.y - grow,
        text.rect.w + 2 * grow,
        text.rect.h + 2 * grow,
    );
    let mut m = Mask::new(r);
    for ly in 0..r.h {
        for lx in 0..r.w {
            let (x, y) = (r.x + lx, r.y + ly);
            let v = match sh.direction {
                ShadowDir::Around => {
                    let mut v: f32 = 0.0;
                    for dy in -size..=size {
                        for dx in -size..=size {
                            v = v.max(text.at(x - dx, y - dy));
                        }
                    }
                    v
                }
                ShadowDir::Offset(dx, dy) => text.at(x - dx * size, y - dy * size),
            };
            m.cov[(ly * r.w + lx) as usize] = v;
        }
    }
    if blur > 0 {
        box_blur(&mut m, blur);
    }
    m.clip_to(clip);
    m
}

/// Kastenweichzeichner mit Radius `r`, waagerecht und senkrecht [UNBESTÄTIGT: Form].
fn box_blur(m: &mut Mask, r: i32) {
    let (w, h) = (m.rect.w, m.rect.h);
    let n = (2 * r + 1) as f32;
    let src = m.cov.clone();
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0;
            for k in -r..=r {
                let xx = x + k;
                if xx >= 0 && xx < w {
                    sum += src[(y * w + xx) as usize];
                }
            }
            m.cov[(y * w + x) as usize] = sum / n;
        }
    }
    let src = m.cov.clone();
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0;
            for k in -r..=r {
                let yy = y + k;
                if yy >= 0 && yy < h {
                    sum += src[(yy * w + x) as usize];
                }
            }
            m.cov[(y * w + x) as usize] = sum / n;
        }
    }
}

/// D3: Glyphen von `run` (Maske bei `at`) in Gerätepixeln rastern: (Geräterechteck,
/// Abdeckung). Schriftgröße · s, Lagen · s (`ui-scaling.md` §3.4).
fn raster_device(run: &GlyphRun, at: Rect, pct: u16) -> Option<(Rect, Vec<f32>)> {
    let sc = f32::from(pct) / 100.0;
    let dev = jam_render::scale_rect(at, pct);
    if dev.is_empty() {
        return None;
    }
    let face = Face::parse(&run.data, run.index).ok()?;
    // Glättung nach `gasp` bei der entstehenden Pixelgröße (BUG-079): kleine Schriften, die
    // bei 100 % einfarbig sind, werden skaliert meist geglättet
    let dev_ppem = (run.scale * sc * f32::from(face.units_per_em())).round();
    let gray = run.smooth || gasp_gray(&face, dev_ppem.clamp(1.0, 65535.0) as u16);
    let (ox, oy) = (at.x as f32 * sc, at.y as f32 * sc);
    let mut r = Rasterizer::new(dev.w as usize, dev.h as usize);
    for &(g, pen) in &run.glyphs {
        let mut b = Builder {
            r: &mut r,
            s: run.scale * sc,
            ox: ox + pen * sc - dev.x as f32,
            oy: oy + run.baseline as f32 * sc - dev.y as f32,
            slant: run.slant,
            start: point(0.0, 0.0),
            last: point(0.0, 0.0),
        };
        face.outline_glyph(ttf_parser::GlyphId(g), &mut b);
    }
    let mut cov = vec![0f32; dev.w as usize * dev.h as usize];
    r.for_each_pixel_2d(|x, y, a| {
        let a = a.clamp(0.0, 1.0);
        cov[y as usize * dev.w as usize + x as usize] = if gray {
            a
        } else if a >= 0.5 {
            1.0
        } else {
            0.0
        };
    });
    if run.bold {
        // künstlich fett: um s Pixel nach rechts verbreitern
        let n = sc.round().max(1.0) as usize;
        let w = dev.w as usize;
        for row in cov.chunks_mut(w) {
            for x in (1..w).rev() {
                for k in 1..=n.min(x) {
                    row[x] = row[x].max(row[x - k]);
                }
            }
        }
    }
    for &(y, t, x, w) in &run.lines {
        let d = jam_render::scale_rect(Rect::new(at.x + x, at.y + y, w, t), pct);
        let d = d.intersect(&dev);
        for yy in d.y..d.bottom() {
            for xx in d.x..d.right() {
                cov[((yy - dev.y) * dev.w + (xx - dev.x)) as usize] = 1.0;
            }
        }
    }
    // BUG-098: Abschnitte in Ersatzschriften (gleiches Geräterechteck)
    for m in &run.more {
        if let Some((d2, c2)) = raster_device(m, at, pct) {
            if d2 == dev {
                for (a, b) in cov.iter_mut().zip(c2) {
                    *a = a.max(b);
                }
            }
        }
    }
    Some((dev, cov))
}

/// Zeichnet eine Abdeckung in Farbe `argb` (Alpha als Deckkraft, §6).
pub fn draw_mask(s: &mut jam_render::Surface, m: &Mask, argb: u32, clip: &Rect) {
    let a = (argb >> 24) as f32 / 255.0;
    let (r, g, b) = ((argb >> 16) as u8, (argb >> 8) as u8, argb as u8);
    if s.is_scaled() {
        if let Some(run) = &m.run {
            // Maske seit dem Setzen verschoben (z. B. Menüs)?
            let at = Rect::new(run.origin.0, run.origin.1, m.rect.w, m.rect.h);
            let (dx, dy) = (m.rect.x - run.origin.0, m.rect.y - run.origin.1);
            let moved = Rect::new(at.x + dx, at.y + dy, at.w, at.h);
            if let Some((dev, cov)) = raster_device(run, moved, s.scale_pct()) {
                let rc = Rect::new(
                    moved.x + run.clip.x,
                    moved.y + run.clip.y,
                    run.clip.w,
                    run.clip.h,
                );
                let c = s.to_device(clip.intersect(&rc)).intersect(&dev);
                for y in c.y..c.bottom() {
                    for x in c.x..c.right() {
                        let cv = cov[((y - dev.y) * dev.w + (x - dev.x)) as usize];
                        if cv <= 0.0 {
                            continue;
                        }
                        let al = (cv * a).clamp(0.0, 1.0);
                        let pm = |v: u8| (f32::from(v) * al).round() as u8;
                        let px = [pm(b), pm(g), pm(r), (255.0 * al).round() as u8];
                        s.blend_device_pixel(x, y, px, &c);
                    }
                }
                return;
            }
        }
    }
    for ly in 0..m.rect.h {
        for lx in 0..m.rect.w {
            let c = m.cov[(ly * m.rect.w + lx) as usize];
            if c <= 0.0 {
                continue;
            }
            let al = (c * a).clamp(0.0, 1.0);
            let pm = |v: u8| (f32::from(v) * al).round() as u8;
            let px = [pm(b), pm(g), pm(r), (255.0 * al).round() as u8];
            s.blend_pixel(m.rect.x + lx, m.rect.y + ly, px, clip);
        }
    }
}

/// Sprachtabellen des Skins (§1.1): Ressourcen vom Typ 6, Abschnitt `[SkinCustoms]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Localization {
    tables: Vec<(String, HashMap<u32, String>)>,
    default: Option<String>,
    language: String,
}

impl Localization {
    /// Liest die Tabellen und `localizations/@default` aus dem Schema; Sprache `english`.
    pub fn from_skin(skin: &Skin, schema: Option<&Element>) -> Localization {
        let tables = skin
            .resources
            .iter()
            .filter(|r| r.kind == ResourceKind::Language)
            .map(|r| {
                (
                    strip_extension(&r.name).to_lowercase(),
                    parse_language(&r.data),
                )
            })
            .collect();
        let default = schema
            .and_then(|s| s.children_named("localizations").next())
            .and_then(|l| l.get_attr("default"))
            .map(|d| strip_extension(d.trim()).to_lowercase());
        Localization {
            tables,
            default,
            language: "english".into(),
        }
    }

    /// Sprache des Players (Dateiname der Sprachdatei ohne Endung).
    pub fn set_language(&mut self, lang: &str) {
        self.language = strip_extension(lang.trim()).to_lowercase();
    }

    /// Aktive Sprache.
    pub fn language(&self) -> &str {
        &self.language
    }

    fn table(&self) -> Option<&HashMap<u32, String>> {
        let find = |n: &str| self.tables.iter().find(|(k, _)| k == n).map(|(_, t)| t);
        find(&self.language).or_else(|| find(self.default.as_deref()?))
    }

    /// Eintrag N der aktiven Tabelle.
    pub fn entry(&self, n: u32) -> Option<&str> {
        self.table()?.get(&n).map(String::as_str)
    }

    /// Ersetzt jedes `@Lng:N;`; unbekannte Einträge werden leer (§1.1 [UNBESTÄTIGT]).
    pub fn localize(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(p) = find_ci(rest, "@lng:") {
            out.push_str(&rest[..p]);
            let after = &rest[p + 5..];
            let digits = after.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0 && after.as_bytes().get(digits) == Some(&b';') {
                if let Ok(n) = after[..digits].parse::<u32>() {
                    out.push_str(self.entry(n).unwrap_or(""));
                }
                rest = &after[digits + 1..];
            } else {
                out.push_str(&rest[p..p + 5]);
                rest = after;
            }
        }
        out.push_str(rest);
        out
    }
}

fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    hay.as_bytes()
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Sprachdatei: UTF-16LE mit BOM (auch UTF-8 wird gelesen), Abschnitt `[SkinCustoms]`,
/// Zeilen `N=Text`.
pub fn parse_language(data: &[u8]) -> HashMap<u32, String> {
    let text = if data.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = data[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data)).into_owned()
    };
    let mut map = HashMap::new();
    let mut in_section = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') && l.ends_with(']') {
            in_section = l[1..l.len() - 1].trim().eq_ignore_ascii_case("SkinCustoms");
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if let Ok(n) = k.trim().parse::<u32>() {
                map.insert(n, v.trim_end_matches(['\r', '\n']).to_owned());
            }
        }
    }
    map
}

/// Enthält die Vorlage ein Makro (`%` mit Buchstabe oder Ziffer, `skin-templates.md` §1)?
pub fn has_macro(template: &str) -> bool {
    template
        .as_bytes()
        .windows(2)
        .any(|w| w[0] == b'%' && w[1].is_ascii_alphanumeric())
}
