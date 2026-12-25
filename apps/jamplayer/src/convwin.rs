//! Dialog „Konverter“ (X4, JamPlayer-Festlegung): eigenes Fenster im Stil der Einstellungen.
//!
//! **Einstellen:** Format, Encoder („eingebaut“ oder „extern“, je Format gespeichert; F5),
//! Qualität bzw. Stufe (je Format; MP3: VBR/CBR und Stufe), Bit-Tiefe (WAV/AIFF 16/24; FLAC,
//! WavPack, Monkey's Audio auch „wie die Quelle“), Abtastrate (wie die Quelle, 44,1, 48,
//! 88,2 oder 96 kHz), Dither, gleichzeitige Aufträge, Zielordner (Auswahl über die
//! Dateiauswahl), Vorlage für Ordner und Namen (Textfeld) und ein Beispiel aus dem ersten
//! Titel. Fehlt der gewählte Encoder, ist das Format ausgegraut, ein Hinweis nennt das Paket,
//! und „Konvertieren“ ist gesperrt.
//!
//! **Lauf:** je laufender Datei Name und Fortschritt, darunter der Gesamtfortschritt;
//! „Abbrechen“. **Ende:** Zusammenfassung, Fehlerliste, „In Playlist aufnehmen“ und
//! „Schließen“.

use std::path::{Path, PathBuf};

use jam_convert::format::{Engine, MP3_CBR, OPUS_KBPS, WAVPACK_LEVELS};
use jam_convert::template::{self, Values};
use jam_convert::{Encoders, FileState, FileStatus, Format, Mp3Mode};
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_session::settings::{ConvertSettings, CONVERT_FORMATS, CONVERT_RATES};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign};

use crate::i18n::{tr, trf};
use crate::infowin::{field_box, palette, Palette};
use crate::msgwin::{choice, draw_text, foot_line, frame, measure, style, ARROW_W, FOOT_H, HEAD_H};
use crate::textedit::TextEdit;
use jam_ui::{ui_button, Interact};

/// Schlüssel des Fensters (weitere Fenster).
pub const CONV_KEY: u64 = 14;
/// Größe des Fensters.
pub const CONV_SIZE: (u32, u32) = (540, 400);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const CONV_OFFSET: (i32, i32) = (60, 40);

const LABEL_X: i32 = 16;
const CTRL_X: i32 = 170;
const TOP: i32 = HEAD_H + 16;
const ROW_H: i32 = 32;
const FIELD_H: i32 = 22;
const FOOT_BTN: (i32, i32) = (150, 24);
/// Formate in der Reihenfolge der Auswahl
const FORMATS: [&str; 8] = CONVERT_FORMATS;
const RATES: [u32; 5] = CONVERT_RATES;
/// Bit-Tiefen von FLAC, WavPack, Monkey's Audio (0 = wie die Quelle)
const DEPTHS: [u8; 3] = [0, 16, 24];

/// Zeilen der Einstellungen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Format,
    Engine,
    Quality,
    Bits,
    Rate,
    Dither,
    Jobs,
    Folder,
    Template,
}

const ROWS: [Row; 9] = [
    Row::Format,
    Row::Engine,
    Row::Quality,
    Row::Bits,
    Row::Rate,
    Row::Dither,
    Row::Jobs,
    Row::Folder,
    Row::Template,
];

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Prev(Row, u8),
    Next(Row, u8),
    Folder,
    Template,
    /// Fußleiste: erster/zweiter Knopf (je nach Phase)
    Button(u8),
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Drag,
    /// Fenster schließen (Einstellen: verwerfen; Ende: schließen)
    Close,
    /// Lauf starten
    Start,
    /// Zielordner wählen
    ChooseFolder,
    /// laufenden Lauf abbrechen
    CancelRun,
    /// Ergebnisse in die Playlist aufnehmen (und schließen)
    AddToPlaylist,
}

/// Format aus den Einstellungen.
pub fn format_of(c: &ConvertSettings) -> Format {
    match c.format.as_str() {
        "wav" => Format::Wav { bits: c.wav_bits },
        "aiff" => Format::Aiff { bits: c.wav_bits },
        "wavpack" => Format::WavPack {
            level: c.wavpack_level,
        },
        "ape" => Format::Ape { level: c.ape_level },
        "vorbis" => Format::Vorbis {
            quality: c.vorbis_quality,
        },
        "mp3" => Format::Mp3(if c.mp3_vbr {
            Mp3Mode::Vbr(c.mp3_quality)
        } else {
            Mp3Mode::Cbr(c.mp3_bitrate)
        }),
        "opus" => Format::Opus { kbps: c.opus_kbps },
        _ => Format::Flac {
            level: c.flac_level,
        },
    }
}

/// Externes Programm für das gewählte Format (Einstellung „Encoder“)?
pub fn external_of(c: &ConvertSettings) -> bool {
    c.external.contains(&c.format)
}

/// Zielordner aus den Einstellungen (leer: „konvertiert“ neben der ersten Quelle).
pub fn folder_of(c: &ConvertSettings, sources: &[PathBuf]) -> PathBuf {
    if !c.folder.trim().is_empty() {
        return PathBuf::from(c.folder.trim());
    }
    sources
        .first()
        .and_then(|p| p.parent())
        .map_or_else(|| PathBuf::from("konvertiert"), |d| d.join("konvertiert"))
}

/// Werte des Dialogs.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvModel {
    pub cfg: ConvertSettings,
    pub encoders: Encoders,
    /// Prozessoren (Vorgabe der Aufträge)
    pub cpus: u32,
    pub sources: Vec<PathBuf>,
    /// Werte des ersten Titels (Beispiel)
    pub sample: Values,
}

impl ConvModel {
    pub fn format(&self) -> Format {
        format_of(&self.cfg)
    }

    /// Externes Programm gewählt?
    pub fn external(&self) -> bool {
        external_of(&self.cfg)
    }

    /// Weg zum gewählten Format (`None`: Programm fehlt).
    pub fn engine(&self) -> Option<Engine> {
        self.encoders.engine(self.format(), self.external())
    }

    pub fn available(&self) -> bool {
        self.engine().is_some()
    }

    /// Lässt sich die Zeile bedienen?
    pub fn enabled(&self, row: Row) -> bool {
        let f = self.format();
        match row {
            Row::Format => self.available(),
            // Wahl nur, wo es beides gibt
            Row::Engine => f.has_builtin() && f.program().is_some(),
            Row::Quality => !matches!(f, Format::Wav { .. } | Format::Aiff { .. }),
            Row::Bits => f.lossless(),
            _ => true,
        }
    }

    pub fn jobs(&self) -> u32 {
        if self.cfg.jobs == 0 {
            self.cpus.max(1)
        } else {
            self.cfg.jobs
        }
    }

    pub fn folder(&self) -> PathBuf {
        folder_of(&self.cfg, &self.sources)
    }

    /// Beispiel: Zielpfad des ersten Titels (relativ zum Zielordner).
    pub fn example(&self) -> String {
        let rel = template::render(&self.cfg.template, &self.sample, tr("conv.unknown"));
        format!("{}.{}", rel.display(), self.format().extension())
    }

    fn split(&self, row: Row) -> bool {
        row == Row::Quality && self.cfg.format == "mp3"
    }

    /// Wert einer Zeile ändern (`dir` ±1).
    pub fn step(&mut self, row: Row, part: u8, dir: i32) {
        let engine_choice = self.enabled(Row::Engine);
        let c = &mut self.cfg;
        let cycle = |k: usize, n: usize| (k as i32 + dir).rem_euclid(n as i32) as usize;
        let list16 = |list: &[u16], v: u16| {
            let k = list
                .iter()
                .enumerate()
                .min_by_key(|(_, x)| x.abs_diff(v))
                .map_or(0, |(k, _)| k) as i32;
            list[(k + dir).clamp(0, list.len() as i32 - 1) as usize]
        };
        match row {
            Row::Format => {
                let k = FORMATS.iter().position(|f| *f == c.format).unwrap_or(1);
                c.format = FORMATS[cycle(k, FORMATS.len())].into();
            }
            Row::Engine => {
                if engine_choice {
                    let f = c.format.clone();
                    if c.external.contains(&f) {
                        c.external.retain(|x| *x != f);
                    } else {
                        c.external.push(f);
                        c.external.sort();
                    }
                }
            }
            Row::Bits => match c.format.as_str() {
                "wav" | "aiff" => c.wav_bits = if c.wav_bits == 16 { 24 } else { 16 },
                "flac" | "wavpack" | "ape" => {
                    let k = DEPTHS.iter().position(|b| *b == c.bits).unwrap_or(0);
                    c.bits = DEPTHS[cycle(k, DEPTHS.len())];
                }
                _ => {}
            },
            Row::Dither => c.dither = !c.dither,
            Row::Quality => match c.format.as_str() {
                "wav" | "aiff" => {}
                "wavpack" => {
                    c.wavpack_level = (i32::from(c.wavpack_level) + dir)
                        .clamp(0, i32::from(WAVPACK_LEVELS) - 1)
                        as u8;
                }
                "ape" => c.ape_level = (i32::from(c.ape_level) + dir).clamp(1, 5) as u8,
                "vorbis" => c.vorbis_quality = (c.vorbis_quality + dir as i8).clamp(-1, 10),
                "mp3" if part == 0 => c.mp3_vbr = !c.mp3_vbr,
                // V0 ist die beste Stufe: › = besser
                "mp3" if c.mp3_vbr => {
                    c.mp3_quality = (i32::from(c.mp3_quality) - dir).clamp(0, 9) as u8;
                }
                "mp3" => c.mp3_bitrate = list16(&MP3_CBR, c.mp3_bitrate),
                "opus" => c.opus_kbps = list16(&OPUS_KBPS, c.opus_kbps),
                _ => c.flac_level = (i32::from(c.flac_level) + dir).clamp(0, 8) as u8,
            },
            Row::Rate => {
                let k = RATES.iter().position(|r| *r == c.sample_rate).unwrap_or(0);
                c.sample_rate = RATES[cycle(k, RATES.len())];
            }
            Row::Jobs => {
                let max = (self.cpus * 2).max(4);
                let now = if c.jobs == 0 {
                    self.cpus.max(1)
                } else {
                    c.jobs
                };
                c.jobs = (now as i32 + dir).clamp(1, max as i32) as u32;
            }
            Row::Folder | Row::Template => {}
        }
    }

    /// Angezeigter Wert (Teil `part`).
    pub fn value(&self, row: Row, part: u8) -> String {
        let c = &self.cfg;
        match row {
            Row::Format => {
                let f = self.format();
                if self.available() {
                    f.name().to_owned()
                } else {
                    trf("conv.format.missing", &[("name", f.name())])
                }
            }
            Row::Engine => match (self.format().has_builtin(), self.external()) {
                (true, false) => tr("conv.engine.builtin").into(),
                _ => trf(
                    "conv.engine.external",
                    &[("prog", self.format().program().unwrap_or(""))],
                ),
            },
            Row::Bits => match c.format.as_str() {
                "wav" | "aiff" => trf("conv.bits", &[("n", &c.wav_bits.to_string())]),
                "flac" | "wavpack" | "ape" if c.bits == 0 => tr("conv.bits.source").into(),
                "flac" | "wavpack" | "ape" => trf("conv.bits", &[("n", &c.bits.to_string())]),
                _ => trf("conv.bits", &[("n", "16")]),
            },
            Row::Dither => tr(if c.dither {
                "conv.dither.on"
            } else {
                "conv.dither.off"
            })
            .into(),
            Row::Quality => match c.format.as_str() {
                "wav" | "aiff" => "–".into(),
                "wavpack" => tr(match c.wavpack_level {
                    0 => "conv.wv.fast",
                    1 => "conv.wv.normal",
                    2 => "conv.wv.high",
                    _ => "conv.wv.extra",
                })
                .into(),
                "ape" => trf("conv.level", &[("n", &c.ape_level.to_string())]),
                "vorbis" => trf("conv.quality", &[("n", &c.vorbis_quality.to_string())]),
                "mp3" if part == 0 => tr(if c.mp3_vbr { "conv.vbr" } else { "conv.cbr" }).into(),
                "mp3" if c.mp3_vbr => format!("V{}", c.mp3_quality),
                "mp3" => trf("conv.kbps", &[("n", &c.mp3_bitrate.to_string())]),
                "opus" => trf("conv.kbps", &[("n", &c.opus_kbps.to_string())]),
                _ => trf("conv.level", &[("n", &c.flac_level.to_string())]),
            },
            Row::Rate => match c.sample_rate {
                0 => tr("conv.rate.source").into(),
                44100 => "44,1 kHz".into(),
                88200 => "88,2 kHz".into(),
                r => format!("{} kHz", r / 1000),
            },
            Row::Jobs => self.jobs().to_string(),
            Row::Folder => self.folder().display().to_string(),
            Row::Template => c.template.clone(),
        }
    }

    fn label(row: Row) -> &'static str {
        tr(match row {
            Row::Format => "conv.format",
            // steht rechts neben „Format“
            Row::Engine => "conv.format",
            Row::Quality => "conv.quality.label",
            Row::Bits => "conv.bits.label",
            // steht rechts neben „Bit-Tiefe“ (ohne eigene Beschriftung)
            Row::Dither => "conv.bits.label",
            Row::Rate => "conv.rate",
            Row::Jobs => "conv.jobs",
            Row::Folder => "conv.folder",
            Row::Template => "conv.template",
        })
    }
}

/// Stand eines Laufs (zum Zeichnen).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunView {
    pub files: Vec<FileState>,
    pub progress: f32,
    pub finished: bool,
}

impl RunView {
    fn count(&self, f: impl Fn(&FileStatus) -> bool) -> usize {
        self.files.iter().filter(|s| f(&s.status)).count()
    }
    pub fn done(&self) -> usize {
        self.count(|s| *s == FileStatus::Done)
    }
    pub fn failed(&self) -> usize {
        self.count(|s| matches!(s, FileStatus::Failed(_)))
    }
    pub fn cancelled(&self) -> usize {
        self.count(|s| *s == FileStatus::Cancelled)
    }
    pub fn ended(&self) -> usize {
        self.files.iter().filter(|s| s.ended()).count()
    }
}

/// Zustand des Dialogs.
pub struct ConvPane {
    pub look: MenuLook,
    pub palette: Palette,
    pub model: ConvModel,
    pub edit: TextEdit,
    /// Vorlage hat den Tastaturfokus
    pub editing: bool,
    /// Lauf (ab „Konvertieren“)
    pub run: Option<RunView>,
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// D0c: Hover/gedrückt der Bedienelemente
    pub ui: Interact,
}

/// Zeilen des Fensters; Encoder und Dither stehen rechts neben Format bzw. Bit-Tiefe (das
/// Fenster muss auf 640×480 passen).
const LINES: [&[Row]; 7] = [
    &[Row::Format, Row::Engine],
    &[Row::Quality],
    &[Row::Bits, Row::Dither],
    &[Row::Rate],
    &[Row::Jobs],
    &[Row::Folder],
    &[Row::Template],
];

/// Zeile und Hälfte (`None`: ganze Breite) von `row`.
fn slot(row: Row) -> (usize, Option<usize>) {
    for (k, line) in LINES.iter().enumerate() {
        if let Some(h) = line.iter().position(|r| *r == row) {
            return (k, (line.len() > 1).then_some(h));
        }
    }
    (0, None)
}

fn row_y(row: Row) -> i32 {
    TOP + slot(row).0 as i32 * ROW_H
}

fn ctrl(row: Row, size: (u32, u32)) -> Rect {
    let w = size.0 as i32 - CTRL_X - 16;
    match slot(row).1 {
        None => Rect::new(CTRL_X, row_y(row), w, FIELD_H),
        Some(h) => {
            let half = (w - 8) / 2;
            Rect::new(CTRL_X + h as i32 * (half + 8), row_y(row), half, FIELD_H)
        }
    }
}

impl ConvPane {
    pub fn open(look: MenuLook, model: ConvModel) -> ConvPane {
        let (palette, look) = palette(&look);
        let edit = TextEdit::new(&model.cfg.template, false);
        ConvPane {
            look,
            palette,
            model,
            edit,
            editing: false,
            run: None,
            pos: None,
            generation: 0,
            ui: Interact::default(),
        }
    }

    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    /// Stand des Laufs übernehmen; `true` bei Änderung.
    pub fn set_run(&mut self, v: RunView) -> bool {
        if self.run.as_ref() == Some(&v) {
            return false;
        }
        self.run = Some(v);
        self.generation += 1;
        true
    }

    /// Läuft gerade ein Lauf?
    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|r| !r.finished)
    }

    fn fields(&self, row: Row, size: (u32, u32)) -> Vec<(u8, Rect)> {
        let r = ctrl(row, size);
        if self.model.split(row) {
            let w = (r.w - 8) / 2;
            vec![
                (0, Rect::new(r.x, r.y, w, r.h)),
                (1, Rect::new(r.x + w + 8, r.y, w, r.h)),
            ]
        } else {
            vec![(0, r)]
        }
    }

    fn foot_buttons(size: (u32, u32)) -> [Rect; 2] {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        [
            Rect::new(w - 2 * FOOT_BTN.0 - 20, y, FOOT_BTN.0, FOOT_BTN.1),
            Rect::new(w - FOOT_BTN.0 - 12, y, FOOT_BTN.0, FOOT_BTN.1),
        ]
    }

    /// Beschriftung und Bedienbarkeit der Knöpfe der Fußleiste (`None`: kein Knopf).
    fn button_labels(&self) -> [Option<(&'static str, bool)>; 2] {
        match &self.run {
            None => [
                Some(("conv.start", self.model.available())),
                Some(("conv.cancel", true)),
            ],
            Some(r) if !r.finished => [None, Some(("conv.stop", true))],
            Some(r) => [Some(("conv.add", r.done() > 0)), Some(("conv.close", true))],
        }
    }

    /// Stelle unter (`x`, `y`).
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        let labels = self.button_labels();
        for (k, r) in Self::foot_buttons(size).into_iter().enumerate() {
            if r.contains(x, y) && labels[k].is_some_and(|(_, on)| on) {
                return Some(Target::Button(k as u8));
            }
        }
        if self.run.is_some() {
            return None;
        }
        for row in ROWS {
            match row {
                Row::Folder if ctrl(row, size).contains(x, y) => return Some(Target::Folder),
                Row::Template if ctrl(row, size).contains(x, y) => return Some(Target::Template),
                Row::Folder | Row::Template => {}
                _ => {
                    for (part, r) in self.fields(row, size) {
                        if !r.contains(x, y) {
                            continue;
                        }
                        if x < r.x + ARROW_W {
                            return Some(Target::Prev(row, part));
                        }
                        if x >= r.right() - ARROW_W {
                            return Some(Target::Next(row, part));
                        }
                        return None;
                    }
                }
            }
        }
        None
    }

    /// Mitte des Ziels `t` (Tests).
    #[cfg(test)]
    pub fn target_center(&self, t: Target, size: (u32, u32)) -> Option<(i32, i32)> {
        let c = |r: Rect| (r.x + r.w / 2, r.y + r.h / 2);
        match t {
            Target::Button(k) => Some(c(Self::foot_buttons(size)[usize::from(k.min(1))])),
            Target::Folder => Some(c(ctrl(Row::Folder, size))),
            Target::Template => Some(c(ctrl(Row::Template, size))),
            Target::Prev(row, part) | Target::Next(row, part) => {
                let (_, r) = self
                    .fields(row, size)
                    .into_iter()
                    .find(|(p, _)| *p == part)?;
                let x = if matches!(t, Target::Prev(..)) {
                    r.x + ARROW_W / 2
                } else {
                    r.right() - ARROW_W / 2
                };
                Some((x, r.y + r.h / 2))
            }
        }
    }

    /// Vorlage aus dem Textfeld übernehmen.
    fn sync_template(&mut self) {
        self.model.cfg.template = self.edit.text.clone();
    }

    /// Ziel ausführen.
    pub fn activate(&mut self, t: Target) -> Action {
        self.generation += 1;
        if t != Target::Template {
            self.editing = false;
        }
        match t {
            Target::Prev(row, part) => {
                self.model.step(row, part, -1);
                Action::Redraw
            }
            Target::Next(row, part) => {
                self.model.step(row, part, 1);
                Action::Redraw
            }
            Target::Folder => Action::ChooseFolder,
            Target::Template => {
                self.editing = true;
                Action::Redraw
            }
            Target::Button(k) => match (&self.run, k) {
                (None, 0) => self.start(),
                (None, _) => Action::Close,
                (Some(r), _) if !r.finished => Action::CancelRun,
                (Some(_), 0) => Action::AddToPlaylist,
                (Some(_), _) => Action::Close,
            },
        }
    }

    fn start(&mut self) -> Action {
        self.sync_template();
        if !self.model.available() {
            return Action::Redraw;
        }
        if self.model.cfg.template.trim().is_empty() {
            self.model.cfg.template = template::DEFAULT.into();
            self.edit = TextEdit::new(template::DEFAULT, false);
        }
        Action::Start
    }

    /// Mausereignis (Koordinaten im Fenster).
    /// Mausereignis (Koordinaten im Fenster); D0c: Hover und Drücken der Bedienelemente
    /// werden nachgeführt und neu gezeichnet, wenn sie sich ändern.
    pub fn pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        let changed = self.ui.pointer(&ev);
        let a = self.pointer_inner(ev, size);
        if changed {
            self.generation += 1;
            if matches!(a, Action::None) {
                return Action::Redraw;
            }
        }
        a
    }

    fn pointer_inner(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None => {
                    if self.editing {
                        self.editing = false;
                        self.generation += 1;
                        return Action::Redraw;
                    }
                    Action::None
                }
            },
            _ => Action::None,
        }
    }

    /// Taste: im Textfeld bearbeiten; Escape schließt bzw. bricht ab; Eingabe startet.
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        if let Some(r) = &self.run {
            return match k {
                Some(Key::Escape) if !r.finished => Action::CancelRun,
                Some(Key::Escape) => Action::Close,
                Some(Key::Enter) if r.finished && r.done() > 0 => Action::AddToPlaylist,
                Some(Key::Enter) if r.finished => Action::Close,
                _ => Action::None,
            };
        }
        match k {
            Some(Key::Escape) if self.editing => {
                self.editing = false;
                self.generation += 1;
                return Action::Redraw;
            }
            Some(Key::Escape) => return Action::Close,
            Some(Key::Enter) => return self.start(),
            _ => {}
        }
        if !self.editing {
            return Action::None;
        }
        self.generation += 1;
        let e = &mut self.edit;
        if let (Some(t), false, false) = (text, m.ctrl, m.alt) {
            if t.chars().any(char::is_control) {
                return Action::None;
            }
            e.insert(t);
            self.sync_template();
            return Action::Redraw;
        }
        match k {
            Some(Key::Backspace) => e.backspace(),
            Some(Key::Delete) => e.delete(),
            Some(Key::Left) => e.left(m.shift),
            Some(Key::Right) => e.right(m.shift),
            Some(Key::Home) => e.home(m.shift),
            Some(Key::End) => e.end(m.shift),
            Some(Key::Char('a')) if m.ctrl => e.select_all(),
            _ => return Action::None,
        }
        self.sync_template();
        Action::Redraw
    }

    fn render_input(&self, s: &mut Surface, r: Rect) {
        let c = &self.palette;
        let look = &self.look;
        jam_ui::input_box(s, c, &self.ui, r, true, self.editing);
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let st = style(look, false);
        let e = &self.edit;
        let caret = measure(look, &st, &e.text[..e.cursor]);
        let scroll = (caret - inner.w + 2).max(0);
        let sel = e.selection().filter(|_| self.editing).map(|(a, b)| {
            let (xa, xb) = (
                measure(look, &st, &e.text[..a]),
                measure(look, &st, &e.text[..b]),
            );
            Rect::new(inner.x + xa - scroll, inner.y + 1, xb - xa, inner.h - 2)
        });
        let clip = inner.intersect(&s.bounds());
        let tr_ = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
        if !e.text.is_empty() {
            if let Some(l) = text::layout_text_in(&look.fonts, &st, &e.text, tr_, clip, s.bounds())
            {
                jam_ui::draw_edit_text(s, &l, sel, clip);
            }
        }
        if self.editing {
            s.fill_rect(
                Rect::new(inner.x + caret - scroll, inner.y + 2, 1, inner.h - 4),
                Pargb::from_argb(c.fg),
                &inner,
            );
        }
    }

    /// Fortschrittsbalken.
    fn bar(&self, s: &mut Surface, r: Rect, p: f32) {
        let c = &self.palette;
        field_box(s, r, c.field, c.border);
        let w = ((r.w - 2) as f32 * p.clamp(0.0, 1.0)).round() as i32;
        if w > 0 {
            let all = s.bounds();
            s.fill_rect(
                Rect::new(r.x + 1, r.y + 1, w, r.h - 2),
                Pargb::from_argb(c.select),
                &all,
            );
        }
    }

    fn render_setup(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let look = &self.look;
        let w = size.0 as i32;
        for row in ROWS {
            if slot(row).1.is_none_or(|h| h == 0) {
                draw_text(
                    s,
                    look,
                    &style(look, false),
                    ConvModel::label(row),
                    Rect::new(LABEL_X, row_y(row), CTRL_X - LABEL_X - 8, FIELD_H),
                );
            }
            match row {
                Row::Folder => {
                    let r = ctrl(row, size);
                    ui_button(s, c, &self.ui, r, c.field, true);
                    let mut st = style(look, false);
                    st.halign = HAlign::Left;
                    let inner = Rect::new(r.x + 6, r.y, r.w - 12, r.h);
                    draw_text(s, look, &st, &self.model.value(row, 0), inner);
                }
                Row::Template => self.render_input(s, ctrl(row, size)),
                _ => {
                    let on = self.model.enabled(row);
                    for (part, r) in self.fields(row, size) {
                        choice(s, look, c, &self.ui, r, &self.model.value(row, part), on);
                    }
                }
            }
        }
        // Beispiel und Hinweise
        let y = row_y(Row::Template) + ROW_H;
        let mut dim = style(look, false);
        dim.color = c.dim;
        draw_text(
            s,
            look,
            &dim,
            tr("conv.example"),
            Rect::new(LABEL_X, y, CTRL_X - LABEL_X - 8, FIELD_H),
        );
        draw_text(
            s,
            look,
            &dim,
            &self.model.example(),
            Rect::new(CTRL_X, y, w - CTRL_X - 16, FIELD_H),
        );
        draw_text(
            s,
            look,
            &dim,
            tr("conv.placeholders"),
            Rect::new(LABEL_X, y + FIELD_H + 4, w - 2 * LABEL_X, FIELD_H),
        );
        let f = self.model.format();
        if !self.model.available() {
            let mut st = style(look, false);
            st.color = c.error;
            let prog = f.program().unwrap_or("");
            let msg = match f.package() {
                Some(pkg) => trf("conv.missing", &[("prog", prog), ("pkg", pkg)]),
                None => trf("conv.missing.nopkg", &[("prog", prog)]),
            };
            draw_text(
                s,
                look,
                &st,
                &msg,
                Rect::new(LABEL_X, y + 2 * (FIELD_H + 4), w - 2 * LABEL_X, FIELD_H),
            );
        }
    }

    fn render_run(&self, s: &mut Surface, size: (u32, u32), r: &RunView) {
        let c = &self.palette;
        let look = &self.look;
        let (w, h) = (size.0 as i32, size.1 as i32);
        let n = r.files.len();
        let head = if r.finished {
            trf(
                "conv.summary",
                &[
                    ("done", &r.done().to_string()),
                    ("failed", &r.failed().to_string()),
                    ("cancelled", &r.cancelled().to_string()),
                ],
            )
        } else {
            trf(
                "conv.running",
                &[("k", &r.ended().to_string()), ("n", &n.to_string())],
            )
        };
        draw_text(
            s,
            look,
            &style(look, true),
            &head,
            Rect::new(LABEL_X, TOP, w - 2 * LABEL_X, FIELD_H),
        );
        self.bar(
            s,
            Rect::new(LABEL_X, TOP + ROW_H, w - 2 * LABEL_X, 14),
            r.progress,
        );
        let mut y = TOP + 2 * ROW_H;
        let bottom = h - FOOT_H - 8;
        let name = |p: &Path| {
            p.file_name().map_or_else(
                || p.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
        };
        if !r.finished {
            // laufende Dateien
            for f in r.files.iter().filter(|f| f.status == FileStatus::Running) {
                if y + FIELD_H > bottom {
                    break;
                }
                let split = w * 3 / 5;
                draw_text(
                    s,
                    look,
                    &style(look, false),
                    &name(&f.source),
                    Rect::new(LABEL_X, y, split - LABEL_X - 8, FIELD_H),
                );
                self.bar(
                    s,
                    Rect::new(split, y + 4, w - split - LABEL_X, 14),
                    f.progress,
                );
                y += FIELD_H + 4;
            }
            return;
        }
        // Fehlerliste
        let mut err = style(look, false);
        err.color = c.error;
        let errors: Vec<_> = r
            .files
            .iter()
            .filter_map(|f| match &f.status {
                FileStatus::Failed(m) => Some(format!("{}: {m}", name(&f.source))),
                _ => None,
            })
            .collect();
        let fit = ((bottom - y) / (FIELD_H + 2)).max(1) as usize;
        for (k, e) in errors.iter().enumerate() {
            let line = if k + 1 == fit && errors.len() > fit {
                trf("conv.more", &[("n", &(errors.len() - k).to_string())])
            } else {
                e.clone()
            };
            draw_text(
                s,
                look,
                &err,
                &line,
                Rect::new(LABEL_X, y, w - 2 * LABEL_X, FIELD_H),
            );
            y += FIELD_H + 2;
            if k + 1 == fit {
                break;
            }
        }
    }

    /// Bild des Dialogs.
    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        self.ui.begin();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let c = &self.palette;
        let look = &self.look;
        frame(&mut s, look, c, tr("conv.title"));
        match &self.run {
            None => self.render_setup(&mut s, size),
            Some(r) => self.render_run(&mut s, size, r),
        }
        foot_line(&mut s, c, size);
        if self.run.is_none() {
            let mut st = style(look, false);
            st.color = c.dim;
            let n = self.model.sources.len().to_string();
            draw_text(
                &mut s,
                look,
                &st,
                &trf("conv.count", &[("n", &n)]),
                Rect::new(
                    12,
                    size.1 as i32 - FOOT_H,
                    size.0 as i32 - 2 * FOOT_BTN.0 - 44,
                    FOOT_H,
                ),
            );
        }
        for (k, r) in Self::foot_buttons(size).into_iter().enumerate() {
            let Some((label, on)) = self.button_labels()[k] else {
                continue;
            };
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = style(look, k == 0);
            st.halign = HAlign::Center;
            if !on {
                st.color = c.dim;
            }
            draw_text(&mut s, look, &st, tr(label), r);
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(enc: Encoders) -> ConvModel {
        ConvModel {
            cfg: ConvertSettings::default(),
            encoders: enc,
            cpus: 4,
            sources: vec![PathBuf::from("/m/a/01.wav"), PathBuf::from("/m/b/02.wav")],
            sample: Values {
                artist: "Band".into(),
                album: "Platte".into(),
                title: "Lied".into(),
                track: Some(1),
                file_name: "01".into(),
                ..Values::default()
            },
        }
    }

    fn pane(enc: Encoders) -> ConvPane {
        ConvPane::open(MenuLook::fallback(Default::default()), model(enc))
    }

    #[test]
    fn values_steps_and_limits() {
        let mut m = model(Encoders::only(&["flac", "lame"]));
        assert_eq!(m.format(), Format::Flac { level: 5 });
        assert_eq!(m.value(Row::Quality, 0), "Stufe 5");
        for _ in 0..5 {
            m.step(Row::Quality, 0, 1);
        }
        assert_eq!(m.cfg.flac_level, 8);
        assert_eq!(m.example(), "Band/Platte/01 - Lied.flac");
        assert_eq!(m.folder(), PathBuf::from("/m/a/konvertiert"));
        // FLAC: eingebaut (Vorgabe) oder extern
        assert_eq!(m.value(Row::Engine, 0), "eingebaut");
        assert_eq!(m.engine(), Some(Engine::Builtin));
        m.step(Row::Engine, 0, 1);
        assert_eq!(m.value(Row::Engine, 0), "extern (flac)");
        assert_eq!(m.engine(), Some(Engine::External));
        assert_eq!(m.cfg.external, ["flac"]);
        m.step(Row::Engine, 0, 1);
        assert!(m.cfg.external.is_empty());
        // Bit-Tiefe: wie die Quelle → 16 → 24
        assert_eq!(m.value(Row::Bits, 0), "wie die Quelle");
        m.step(Row::Bits, 0, 1);
        assert_eq!(m.value(Row::Bits, 0), "16 bit");
        m.step(Row::Dither, 0, 1);
        assert!(!m.cfg.dither);
        assert_eq!(m.value(Row::Dither, 0), "Dither aus");
        // WavPack: Stufen mit Namen, eingebaut
        m.step(Row::Format, 0, 1);
        assert_eq!(m.format(), Format::WavPack { level: 1 });
        assert_eq!(m.value(Row::Quality, 0), "normal");
        m.step(Row::Quality, 0, 1);
        assert_eq!(m.value(Row::Quality, 0), "hoch");
        assert!(m.available());
        // Monkey's Audio: nur extern, `mac` fehlt
        m.step(Row::Format, 0, 1);
        assert_eq!(m.format(), Format::Ape { level: 2 });
        assert!(!m.available());
        assert!(!m.enabled(Row::Engine));
        assert_eq!(m.value(Row::Engine, 0), "extern (mac)");
        // MP3: zwei Felder; VBR › = bessere Stufe
        m.step(Row::Format, 0, 1);
        m.step(Row::Format, 0, 1);
        assert_eq!(m.cfg.format, "mp3");
        assert!(!m.enabled(Row::Engine));
        assert!(m.split(Row::Quality));
        assert_eq!(m.value(Row::Quality, 1), "V2");
        m.step(Row::Quality, 1, 1);
        assert_eq!(m.value(Row::Quality, 1), "V1");
        m.step(Row::Quality, 0, 1);
        assert_eq!(m.value(Row::Quality, 0), "CBR");
        assert_eq!(m.value(Row::Quality, 1), "320 kbit/s");
        m.step(Row::Quality, 1, 1);
        assert_eq!(m.cfg.mp3_bitrate, 320);
        m.step(Row::Quality, 1, -1);
        assert_eq!(m.cfg.mp3_bitrate, 256);
        // Opus fehlt
        m.step(Row::Format, 0, 1);
        assert_eq!(m.format(), Format::Opus { kbps: 128 });
        assert!(!m.available());
        assert_eq!(m.value(Row::Format, 0), "Opus (fehlt)");
        // Rate, Aufträge
        m.step(Row::Rate, 0, 1);
        assert_eq!(m.value(Row::Rate, 0), "44,1 kHz");
        m.step(Row::Rate, 0, 1);
        m.step(Row::Rate, 0, 1);
        assert_eq!(m.value(Row::Rate, 0), "88,2 kHz");
        assert_eq!(m.jobs(), 4);
        m.step(Row::Jobs, 0, -1);
        assert_eq!(m.jobs(), 3);
        for _ in 0..20 {
            m.step(Row::Jobs, 0, 1);
        }
        assert_eq!(m.jobs(), 8);
    }

    /// Encoder und Dither stehen rechts neben Format bzw. Bit-Tiefe; alle Felder getrennt
    /// treffbar, das Fenster bleibt 540×400 (passt auf 640×480).
    #[test]
    fn paired_rows_hit_separately() {
        let p = pane(Encoders::only(&["flac"]));
        let size = CONV_SIZE;
        assert!(size.1 <= 400);
        for row in ROWS {
            if matches!(row, Row::Folder | Row::Template) {
                continue;
            }
            for t in [Target::Prev(row, 0), Target::Next(row, 0)] {
                let (x, y) = p.target_center(t, size).unwrap();
                assert_eq!(p.hit(x, y, size), Some(t), "{t:?}");
            }
        }
        assert_eq!(row_y(Row::Engine), row_y(Row::Format));
        assert_eq!(row_y(Row::Dither), row_y(Row::Bits));
        assert!(ctrl(Row::Format, size).right() < ctrl(Row::Engine, size).x);
        // Beispiel und Hinweise enden über der Fußleiste
        assert!(
            row_y(Row::Template) + ROW_H + 2 * (FIELD_H + 4) + FIELD_H <= size.1 as i32 - FOOT_H
        );
    }

    #[test]
    fn missing_encoder_blocks_start() {
        let mut p = pane(Encoders::only(&[]));
        let size = CONV_SIZE;
        // FLAC geht eingebaut immer, extern nur mit `flac`
        assert!(p.model.available());
        p.activate(Target::Next(Row::Engine, 0));
        assert!(!p.model.available());
        assert!(p.render(size).is_some());
        p.activate(Target::Next(Row::Engine, 0));
        p.model.cfg.format = "vorbis".into();
        assert!(!p.model.available());
        let (x, y) = p.target_center(Target::Button(0), size).unwrap();
        assert_eq!(p.hit(x, y, size), None, "gesperrt");
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Redraw
        );
        // Monkey's Audio fehlt auch, WavPack ist eingebaut
        p.activate(Target::Prev(Row::Format, 0));
        assert_eq!(p.model.cfg.format, "ape");
        assert_eq!(p.activate(Target::Button(0)), Action::Redraw);
        p.activate(Target::Prev(Row::Format, 0));
        assert_eq!(p.model.cfg.format, "wavpack");
        assert_eq!(p.activate(Target::Button(0)), Action::Start);
        assert!(p.render(size).is_some());
    }

    #[test]
    fn template_editing_and_run_phases() {
        let mut p = pane(Encoders::only(&["flac"]));
        let m = KeyModifiers::default();
        assert_eq!(p.key(None, Some("x"), m), Action::None, "ohne Fokus");
        let (x, y) = p.target_center(Target::Template, CONV_SIZE).unwrap();
        assert_eq!(
            p.pointer(PointerEvent::Pressed(x, y, PointerButton::Left), CONV_SIZE),
            Action::Redraw
        );
        p.edit.select_all();
        assert_eq!(
            p.key(Some(Key::Char('t')), Some("%Title%"), m),
            Action::Redraw
        );
        assert_eq!(p.model.example(), "Lied.flac");
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::Redraw);
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::Close);
        assert_eq!(p.key(Some(Key::Enter), None, m), Action::Start);
        // Lauf
        let mut v = RunView {
            files: vec![FileState {
                source: "/m/a/01.wav".into(),
                output: None,
                status: FileStatus::Running,
                progress: 0.5,
            }],
            progress: 0.5,
            finished: false,
        };
        assert!(p.set_run(v.clone()));
        assert!(!p.set_run(v.clone()));
        assert!(p.render(CONV_SIZE).is_some());
        assert_eq!(p.activate(Target::Button(1)), Action::CancelRun);
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::CancelRun);
        v.files[0].status = FileStatus::Failed("kaputt".into());
        v.finished = true;
        p.set_run(v.clone());
        let (x, y) = p.target_center(Target::Button(0), CONV_SIZE).unwrap();
        assert_eq!(p.hit(x, y, CONV_SIZE), None, "nichts aufzunehmen");
        assert!(p.render(CONV_SIZE).is_some());
        v.files[0].status = FileStatus::Done;
        p.set_run(v);
        assert_eq!(p.activate(Target::Button(0)), Action::AddToPlaylist);
        assert_eq!(p.activate(Target::Button(1)), Action::Close);
    }
}
