//! Zeit-, Ziffern- und Laufschriftanzeigen (`skin-displays.md` v0.1, Testversion T2b).

use jam_render::{Rect, Surface};

use super::{draw_skin_image, props, Form, NodeKind};
use crate::template::{self, TextValue};
use crate::text::{self, HAlign, VAlign};

/// Einzelbild für `:` (§1).
const COLON: u32 = 10;
/// Einzelbild für `–` (Überlauf, Minus).
const DASH: u32 = 11;
/// Einzelbild für das Leerzeichen.
const SPACE: u32 = 12;

/// Vorgabevorlage der Laufschrift (§4.1, frisches Profil).
pub const RUNNING_LINE_TEMPLATE: &str = ".:: %Duration :: %IF(%Artist,%Artist - %Title,%Title) :: \
%FileFormat :: %SampleRate, %BitRate, %FileSize ::.";

/// Ruhelage der Laufschrift: Stift bei x = 6 relativ zur linken Kante; das erste gezeichnete
/// Pixel liegt damit bei etwa 7 (§4.3 [UNBESTÄTIGT], Rückfrage 131).
pub const RUNNING_REST_X: i32 = 6;

/// Text für `cells` Zellen (§1): rechtsbündig, links mit Leerzeichen aufgefüllt; zu lang →
/// die ersten `cells − 1` Zeichen und `–`.
pub fn fit_cells(text: &str, cells: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if cells == 0 {
        return String::new();
    }
    if chars.len() > cells {
        let mut s: String = chars[..cells - 1].iter().collect();
        s.push('–');
        return s;
    }
    let mut s = " ".repeat(cells - chars.len());
    s.extend(chars);
    s
}

/// Einzelbild für ein Zeichen (§1): `0`–`9`, `:` 10, `-`/`–` 11, Leerzeichen 12.
pub fn digit_frame(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        ':' => Some(COLON),
        '-' | '–' => Some(DASH),
        ' ' => Some(SPACE),
        _ => None,
    }
}

/// Zeittext einer `TimeDisplay` mit `cells` Zellen für `secs` Sekunden (§2): erste passende
/// Form aus lang, kurz, kurz ohne Vorzeichen; sonst Überlauf der kurzen Form. Ergebnis ohne
/// Auffüllung (siehe [`fit_cells`]).
pub fn time_text(secs: i64, cells: usize) -> String {
    let sign = if secs < 0 { "-" } else { "" };
    let a = secs.unsigned_abs();
    let (h, m, s) = (a / 3600, a / 60 % 60, a % 60);
    let long = format!("{sign}{h:02}:{m:02}:{s:02}");
    let short_unsigned = format!("{:02}:{s:02}", a / 60);
    let short = format!("{sign}{short_unsigned}");
    for t in [&long, &short, &short_unsigned] {
        if t.chars().count() <= cells {
            return t.clone();
        }
    }
    short
}

/// Lage der Laufschrift (§4.3) für die Zeit `ms` seit Titelbeginn: Stift der ersten Kopie
/// relativ zur linken Kante und Wiederholabstand P (Kopien bei x + k · P); P = `None`, solange
/// das Band noch nicht läuft (Hereingleiten und Halt: eine Kopie).
/// - Hereingleiten von x = −tw nach rechts, 2 px je 20 ms, bis zur Ruhelage
///   [`RUNNING_REST_X`];
/// - Halt 1 s;
/// - Lauf nach links, 1 px je 20 ms, Endlosband mit P = max(tw + 64, Breite + 26).
pub fn running_offset(ms: u64, tw: i32, width: i32) -> (i32, Option<i32>) {
    let period = (tw + 64).max(width + 26).max(1);
    let start = -tw;
    let slide_px = i64::from(RUNNING_REST_X - start).max(0);
    let ticks = (ms / 20) as i64;
    // Hereingleiten: ⌈slide_px / 2⌉ Schritte
    let slide_ticks = (slide_px + 1) / 2;
    if ticks < slide_ticks {
        return (start + (2 * ticks) as i32, None);
    }
    let halt_ticks = 50;
    if ticks < slide_ticks + halt_ticks {
        return (RUNNING_REST_X, None);
    }
    let d = (ticks - slide_ticks - halt_ticks) % i64::from(period);
    (RUNNING_REST_X - d as i32, Some(period))
}

/// Zahlenwert aus einem Anzeigewert: Zeiten in ganzen Sekunden (Restzeit negativ), Zahlen,
/// Text als führende Zahl (`044` → 44, `80.00%` → 80).
fn value_number(v: &TextValue) -> Option<i64> {
    match v {
        TextValue::Number(k) => Some(*k),
        TextValue::Time { ms, .. } => Some((*ms / 1000) as i64),
        TextValue::Remaining { ms } => Some(-((*ms / 1000) as i64)),
        TextValue::Text(t) => {
            let t = t.trim();
            let (neg, rest) = match t.strip_prefix('-') {
                Some(r) => (true, r),
                None => (false, t),
            };
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let k: i64 = digits.parse().ok()?;
            Some(if neg { -k } else { k })
        }
        TextValue::FileInfo(_) => None,
    }
}

impl Form {
    pub(super) fn is_class(&self, i: usize, class: &str) -> bool {
        let n = &self.nodes[i];
        n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case(class)
    }

    /// `TimeDisplay` oder `DigitsDisplay`.
    pub(super) fn is_digit_display(&self, i: usize) -> bool {
        self.is_class(i, "TimeDisplay") || self.is_class(i, "DigitsDisplay")
    }

    /// `RunningLine`.
    pub(super) fn is_running_line(&self, i: usize) -> bool {
        self.is_class(i, "RunningLine") || self.is_marquee(i)
    }

    /// BUG-131: Textanzeige mit `Layout` Marquee, deren Text breiter ist als das Element –
    /// läuft wie die Laufschrift (§4) mit ihrem eigenen Text [UNBESTÄTIGT: Takt und Abstand].
    fn is_marquee(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        if !(self.is_class(i, "TextDisplay") || self.is_class(i, "TextDisplayEx")) {
            return false;
        }
        if !props::value(&n.properties, "Layout")
            .is_some_and(|v| v.to_ascii_lowercase().contains("marquee"))
        {
            return false;
        }
        let Some(txt) = self.text_of(i).filter(|t| !t.is_empty()) else {
            return false;
        };
        text::measure(&self.fonts, &self.running_style(i), &txt).is_some_and(|w| w > n.rect.w)
    }

    /// Zahlenwert am Pin `DisplayValue` (§2, §3): Ausdruck des Bindings angewandt; Anzeigewerte
    /// des Players (Zeiten, Zahlen, Text). Ohne Binding oder Wert 0.
    pub fn display_number(&self, i: usize) -> i64 {
        let n = &self.nodes[i];
        let Some(b) = n
            .bindings
            .iter()
            .rev()
            .find(|b| b.target_pin.eq_ignore_ascii_case("DisplayValue"))
        else {
            return 0;
        };
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        if let Some(v) = self.source_value(&b.source, &b.source_pin, &snapshot) {
            return b.apply(v).as_int();
        }
        self.pin_source
            .display_value(&b.source, self.object_class(&b.source), &b.source_pin)
            .as_ref()
            .and_then(value_number)
            .unwrap_or(0)
    }

    /// Zellenzahl `Digits`; ohne Angabe die Länge des Texts [Übergangslösung, Rückfrage 131].
    fn digits_prop(&self, i: usize) -> Option<usize> {
        props::value(&self.nodes[i].properties, "Digits")
            .and_then(props::parse_int)
            .filter(|&d| d > 0)
            .map(|d| d as usize)
    }

    /// Zellentext einer Zeit- oder Ziffernanzeige (§1–§3), `_` = Leerzeichen-Bild als ` `.
    pub fn digit_cells(&self, i: usize) -> Option<String> {
        let v = self.display_number(i);
        let cells = self.digits_prop(i);
        let text = if self.is_class(i, "TimeDisplay") {
            time_text(v, cells.unwrap_or(usize::MAX))
        } else if self.is_class(i, "DigitsDisplay") {
            v.to_string()
        } else {
            return None;
        };
        let cells = cells.unwrap_or(text.chars().count());
        Some(fit_cells(&text, cells))
    }

    /// Zeichnet die Zellen (§1): Einzelbild je Zeichen in Originalgröße bei
    /// x = X + k · (Bildbreite + `IndentBetweenDigits`), von links nach rechts; Bilder außerhalb
    /// der Textur zeichnen nichts.
    pub(super) fn render_digits(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let Some(cells) = self.digit_cells(i) else {
            return;
        };
        let Some(tex) = self.texture_of(i) else {
            return;
        };
        let Some(img) = self.tinted_image(&tex) else {
            return;
        };
        let Some(f0) = img.frame_rect(0) else {
            return;
        };
        let (fw, fh) = (f0.width as i32, f0.height as i32);
        let n = &self.nodes[i];
        let indent = props::value(&n.properties, "IndentBetweenDigits")
            .and_then(props::parse_int)
            .unwrap_or(0);
        let c = clip.intersect(&n.rect);
        for (k, ch) in cells.chars().enumerate() {
            let Some(frame) = digit_frame(ch).filter(|&f| f < img.frame_count()) else {
                continue;
            };
            let x = n.rect.x + k as i32 * (fw + indent);
            draw_skin_image(s, &img, frame, Rect::new(x, n.rect.y, fw, fh), &c);
        }
    }

    /// Laufschrifttext (§4.1): Vorgabevorlage mit den Daten des laufenden Titels; gestoppt
    /// (keine Titeldaten) leer.
    pub fn running_text(&self, i: usize) -> Option<String> {
        if !self.is_running_line(i) {
            return None;
        }
        if !self.is_class(i, "RunningLine") {
            // BUG-131: Marquee mit eigenem Text
            return self.text_of(i).filter(|t| !t.is_empty());
        }
        let v = self
            .pin_source
            .display_value("prvPlayingFileInfo", None, "FileInfo")?;
        let t = template::render(RUNNING_LINE_TEMPLATE, &v);
        (!t.is_empty()).then_some(t)
    }

    /// Zeit seit Titelbeginn für die Laufschrift; `None` = Ruhelage (Halt).
    pub fn set_running_time(&mut self, ms: Option<u64>) {
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.set_running_time(ms);
        }
        self.running_ms = ms;
    }

    /// Gibt es eine sichtbare Laufschrift mit Text (dann bewegt sie sich)?
    pub fn has_running_text(&self) -> bool {
        (0..self.nodes.len()).any(|i| self.nodes[i].visible && self.running_text(i).is_some())
            || self.docked.iter().any(|d| d.form.has_running_text())
    }

    /// Stifte (absolut) der sichtbaren Kopien des Laufschrifttexts und Textbreite tw.
    pub fn running_pens(&self, i: usize) -> Option<(Vec<i32>, i32)> {
        let txt = self.running_text(i)?;
        let style = self.running_style(i);
        let tw = text::layout_text(
            &self.fonts,
            &style,
            &txt,
            Rect::new(0, 0, 1 << 20, 1 << 10),
            Rect::new(0, 0, 0, 0),
        )?
        .advance;
        let r = self.nodes[i].rect;
        let (x0, period) = match self.running_ms {
            Some(ms) => running_offset(ms, tw, r.w),
            None => (RUNNING_REST_X, None),
        };
        let mut pens = Vec::new();
        let mut x = x0;
        while x < r.w {
            if x + tw > 0 {
                pens.push(r.x + x);
            }
            match period {
                Some(p) => x += p,
                None => break,
            }
        }
        Some((pens, tw))
    }

    /// Gesetzte Kopien des Laufschrifttexts, beschnitten auf `clip` (Fläche des Elements).
    pub(super) fn running_layouts(&self, i: usize, clip: &Rect) -> Vec<(String, text::TextLayout)> {
        let Some((pens, _)) = self.running_pens(i) else {
            return Vec::new();
        };
        let txt = self.running_text(i).unwrap_or_default();
        let style = self.running_style(i);
        let r = self.nodes[i].rect;
        let c = clip.intersect(&r);
        pens.into_iter()
            .filter_map(|pen| {
                let rect = Rect::new(pen, r.y, 1 << 20, r.h);
                text::layout_text_in(&self.fonts, &style, &txt, rect, c, c)
                    .map(|l| (txt.clone(), l))
            })
            .collect()
    }

    fn running_style(&self, i: usize) -> text::TextStyle {
        let f = self.text_font_of(i);
        self.make_style(&f, HAlign::Left, VAlign::Center)
    }

    /// Laufschrift zeichnen (§4.2): Einzelbild 0 von `Skin`, Text (Kopien nach §4.3), mit
    /// `CoverFrame="1"` Einzelbild 1 darüber.
    pub(super) fn render_running_line(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        let r = n.rect;
        let img = self
            .texture_of(i)
            .and_then(|t| self.tinted_image(&t).map(|c| (c.into_owned(), t)));
        if let Some((img, _)) = &img {
            draw_skin_image(s, img, 0, r, clip);
        }
        let c = clip.intersect(&r);
        if self.text_enabled {
            for (_, t) in self.running_layouts(i, &c) {
                if let Some((m, col)) = &t.shadow {
                    text::draw_mask(s, m, *col, &c);
                }
                text::draw_mask(s, &t.mask, t.color, &c);
            }
        }
        let cover = props::find(&n.properties, "Skin")
            .and_then(|p| {
                p.attributes
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("CoverFrame"))
            })
            .is_some_and(|(_, v)| props::parse_bool(v).unwrap_or(false));
        if let (true, Some((img, _))) = (cover, &img) {
            if img.frame_count() >= 2 {
                draw_skin_image(s, img, 1, r, clip);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_and_overflow() {
        assert_eq!(fit_cells("1411", 2), "1–");
        assert_eq!(fit_cells("1411", 6), "  1411");
        assert_eq!(fit_cells("00:05", 4), "00:–");
        assert_eq!(digit_frame(' '), Some(12));
        assert_eq!(digit_frame('–'), Some(11));
    }

    #[test]
    fn running_model() {
        // Hereingleiten ab −tw, 2 px je 20 ms
        assert_eq!(running_offset(0, 400, 120).0, -400);
        assert_eq!(running_offset(20, 400, 120).0, -398);
        // 203 Schritte bis zur Ruhelage 6 (≈ 4 s)
        assert_eq!(running_offset(203 * 20, 400, 120).0, 6);
        assert_eq!(running_offset(203 * 20 + 999, 400, 120).0, 6);
        // Lauf: 1 px je 20 ms nach links
        let run = (203 + 50) * 20;
        assert_eq!(running_offset(run + 20, 400, 120).0, 5);
        assert_eq!(running_offset(run + 100 * 20, 400, 120).0, -94);
        // Wiederholabstand erst im Lauf
        assert_eq!(running_offset(0, 398, 120).1, None);
        assert_eq!(running_offset(run, 400, 120).1, Some(464));
        assert_eq!(running_offset(run, 400, 970).1, Some(996));
        assert_eq!(running_offset(run + 464 * 20, 400, 120).0, 6);
    }
}
