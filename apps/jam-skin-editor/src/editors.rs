//! Editoren je Typ (Z2): Zustand der Eingabe, Prüfung mit Begründung und Ergebnis.
//!
//! Zahl (Ganzzahl; Wertebereiche kennt E0 noch nicht, Rückfrage 341), Bool, Aufzählung,
//! Farbe (`AARRGGBB` oder `RRGGBB`, Farbfeld und Palette), Text, Zahlenlisten (Rechteck,
//! Abstände, Punkt), Schrift (Name, Größe, Stil, Farbe), Ressourcen-Verweis, Elementname.
//! Das Fenster zeichnet den Editor und gibt Tasten/Klicks hierher; jede gültige Eingabe wird
//! sofort übernommen (Vorschau live), ungültige werden abgelehnt und erklärt.

use jam_render::window::Key;
use jam_skin_format::xml::Element;

use crate::edit::{self, PropKey};
use crate::i18n::{tr, trf};
use crate::inspect::{color_hex, EditKind, ResKind};

/// Schrift als Ganzes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontValue {
    pub name: String,
    /// `Height` (negativ = Pixel)
    pub height: i32,
    /// ARGB
    pub color: u32,
    /// fett, kursiv, unterstrichen, durchgestrichen
    pub style: [bool; 4],
}

/// Stilnamen der Komma-Liste (`skin-text.md` §2.1).
pub const STYLE_NAMES: [&str; 4] = ["fsBold", "fsItalic", "fsUnderline", "fsStrikeout"];
/// Bits der Kurzform: fett 2, kursiv 1, unterstrichen 4, durchgestrichen 8.
const STYLE_BITS: [u32; 4] = [2, 1, 4, 8];

/// Ergebnis einer gültigen Eingabe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// Wert setzen
    Set(String),
    /// Wert entfernen (Ressourcen-Verweis „keiner“)
    Remove,
    /// Schrift setzen (Kurzform oder Untereigenschaften)
    Font(FontValue),
    /// Bindung setzen (Felder nach `edit::BINDING_ATTRS`; Z5)
    Binding(Vec<String>),
}

/// Ein offener Editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldEditor {
    pub kind: EditKind,
    pub key: PropKey,
    /// angezeigter Name der Eigenschaft
    pub label: String,
    /// Texteingaben (je Feld)
    pub fields: Vec<String>,
    /// Feld mit Fokus (bei Schriften: 0 Name, 1 Größe, 2 Farbe, 3–6 Stil)
    pub focus: usize,
    /// Auswahllisten (Bool, Aufzählung, Ressourcen; „“ = keine)
    pub options: Vec<String>,
    pub choice: usize,
    /// Schriftstil
    pub style: [bool; 4],
    /// Schrift in Kurzform `Name,Farbe,Höhe,Stil`
    pub compact: bool,
    /// Begründung, warum die Eingabe abgelehnt wird
    pub error: Option<String>,
    /// „Auf Vorgabe zurücksetzen“ verfügbar
    pub resettable: bool,
    /// Länge der Befehlsliste beim Öffnen (Abbrechen nimmt spätere Schritte dieses Felds zurück)
    pub base: usize,
    /// Bildlauf der Auswahlliste
    pub scroll: usize,
}

/// Farbe aus der Eingabe: `AARRGGBB`, `RRGGBB` (deckend), optional mit `#`.
pub fn parse_hex_color(s: &str) -> Option<u32> {
    let t = s.trim().trim_start_matches('#');
    if !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match t.len() {
        8 => u32::from_str_radix(t, 16).ok(),
        6 => u32::from_str_radix(t, 16).ok().map(|v| 0xFF00_0000 | v),
        _ => None,
    }
}

/// Windows-Farbe 0x00BBGGRR ↔ ARGB (Kurzform der Schrift, `skin-text.md` §2.1).
fn argb_to_windows(c: u32) -> u32 {
    let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
    (b << 16) | (g << 8) | r
}

fn windows_to_argb(v: &str) -> Option<u32> {
    let n: i64 = v.trim().parse().ok()?;
    let u = n as u32;
    if u >> 24 == 0xFF {
        return Some(0xFF00_0000);
    }
    let (r, g, b) = (u & 255, (u >> 8) & 255, (u >> 16) & 255);
    Some(0xFF00_0000 | (r << 16) | (g << 8) | b)
}

fn sub_value(e: &Element, n: &str) -> Option<String> {
    let c = e.children.iter().find(|c| {
        c.name == "property"
            && c.get_attr("name")
                .is_some_and(|x| x.eq_ignore_ascii_case(n))
    })?;
    c.get_attr("value")
        .map(str::to_owned)
        .or_else(|| sub_value(c, "Value"))
}

/// Schrift aus dem `property`-Element lesen (Kurzform oder Untereigenschaften).
pub fn read_font(p: Option<&Element>) -> (FontValue, bool) {
    let mut f = FontValue {
        name: "Tahoma".into(),
        height: -11,
        color: 0xFF00_0000,
        style: [false; 4],
    };
    let Some(p) = p else {
        return (f, false);
    };
    if let Some(v) = p.get_attr("value") {
        let parts: Vec<&str> = v.split(',').map(str::trim).collect();
        if let Some(n) = parts.first().filter(|n| !n.is_empty()) {
            f.name = (*n).to_owned();
        }
        if let Some(c) = parts.get(1).and_then(|c| windows_to_argb(c)) {
            f.color = c;
        }
        if let Some(h) = parts.get(2).and_then(|h| h.parse().ok()) {
            f.height = h;
        }
        if let Some(b) = parts.get(3).and_then(|b| b.parse::<u32>().ok()) {
            for (i, bit) in STYLE_BITS.iter().enumerate() {
                f.style[i] = b & bit != 0;
            }
        }
        return (f, true);
    }
    if let Some(n) = sub_value(p, "Name") {
        f.name = n;
    }
    if let Some(h) = sub_value(p, "Height").and_then(|h| h.trim().parse().ok()) {
        f.height = h;
    }
    if let Some(c) = sub_value(p, "Color").and_then(|c| c.trim().parse::<i64>().ok()) {
        f.color = c as u32;
    }
    if let Some(s) = sub_value(p, "Style") {
        for t in s.split(',').map(str::trim) {
            if let Some(i) = STYLE_NAMES.iter().position(|n| n.eq_ignore_ascii_case(t)) {
                f.style[i] = true;
            }
        }
    }
    (f, false)
}

/// Schrift in das Element schreiben (Kurzform bleibt Kurzform; sonst Untereigenschaften).
pub fn write_font(el: &mut Element, names: &[String], f: &FontValue, compact: bool) {
    let join = |extra: &str| {
        let mut n = names.to_vec();
        n.push(extra.to_owned());
        n
    };
    if compact {
        let bits: u32 = (0..4).filter(|&i| f.style[i]).map(|i| STYLE_BITS[i]).sum();
        let v = format!(
            "{},{},{},{}",
            f.name,
            argb_to_windows(f.color),
            f.height,
            bits
        );
        edit::set_value(
            el,
            &PropKey {
                names: names.to_vec(),
                attr: "value".into(),
            },
            Some(&v),
        );
        return;
    }
    let set = |el: &mut Element, n: &str, v: Option<&str>| {
        edit::set_value(
            el,
            &PropKey {
                names: join(n),
                attr: "value".into(),
            },
            v,
        );
    };
    set(el, "Name", Some(&f.name));
    set(el, "Height", Some(&f.height.to_string()));
    // Farbe als Wert bzw. als Unterwert `Value`, wenn so vorhanden
    let color_has_value = edit::find_prop(el, &join("Color")).is_some_and(|c| {
        c.children
            .iter()
            .any(|x| x.get_attr("name") == Some("Value"))
    });
    if color_has_value {
        let mut n = join("Color");
        n.push("Value".into());
        edit::set_value(
            el,
            &PropKey {
                names: n,
                attr: "value".into(),
            },
            Some(&f.color.to_string()),
        );
    } else {
        set(el, "Color", Some(&f.color.to_string()));
    }
    let style: Vec<&str> = (0..4)
        .filter(|&i| f.style[i])
        .map(|i| STYLE_NAMES[i])
        .collect();
    set(
        el,
        "Style",
        (!style.is_empty()).then(|| style.join(",")).as_deref(),
    );
}

impl FieldEditor {
    /// Editor für den Wert `current` (gesetzt) bzw. die Vorgabe `default`. `prop` = gesetztes
    /// `property`-Element (für Schriften), `resources` = Namen passender Ressourcen.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        kind: EditKind,
        key: PropKey,
        label: &str,
        current: Option<&str>,
        default: Option<&str>,
        prop: Option<&Element>,
        resources: &[String],
        resettable: bool,
        base: usize,
    ) -> FieldEditor {
        let start = current.or(default).unwrap_or("").trim().to_owned();
        let mut e = FieldEditor {
            kind: kind.clone(),
            key,
            label: label.to_owned(),
            fields: Vec::new(),
            focus: 0,
            options: Vec::new(),
            choice: 0,
            style: [false; 4],
            compact: false,
            error: None,
            resettable,
            base,
            scroll: 0,
        };
        let pick = |opts: &mut Vec<String>, v: &str| -> usize {
            match opts.iter().position(|o| o.eq_ignore_ascii_case(v)) {
                Some(i) => i,
                None => {
                    opts.push(v.to_owned());
                    opts.len() - 1
                }
            }
        };
        match &kind {
            EditKind::Number | EditKind::Text | EditKind::Name => {
                let v = if kind == EditKind::Number && start.parse::<i64>().is_err() {
                    String::new()
                } else {
                    start
                };
                e.fields = vec![v];
            }
            EditKind::Bool => {
                e.options = vec!["True".into(), "False".into()];
                e.choice = usize::from(!start.eq_ignore_ascii_case("true"));
            }
            EditKind::Enum(vals) => {
                e.options = vals.clone();
                e.choice = if start.is_empty() {
                    0
                } else {
                    pick(&mut e.options, &start)
                };
            }
            EditKind::Color => {
                let hex = current
                    .and_then(color_hex)
                    .or_else(|| {
                        default
                            .filter(|d| parse_hex_color(d).is_some())
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| "FF000000".into());
                e.fields = vec![hex];
            }
            EditKind::List(labels) => {
                let src = start.trim_matches(|c| c == '(' || c == ')');
                let mut parts: Vec<String> = src.split(',').map(|p| p.trim().to_owned()).collect();
                parts.resize(labels.len(), "0".into());
                if src.is_empty() {
                    parts = vec!["0".into(); labels.len()];
                }
                e.fields = parts;
            }
            EditKind::Binding => {
                let link = edit::binding_index(&e.key).flatten().and_then(|i| {
                    prop.and_then(|p| p.children.iter().filter(|c| c.name == "link").nth(i))
                });
                e.fields = edit::BINDING_ATTRS
                    .iter()
                    .map(|a| link.and_then(|l| l.get_attr(a)).unwrap_or("").to_owned())
                    .collect();
            }
            EditKind::Font => {
                let (f, compact) = read_font(prop);
                e.fields = vec![f.name, f.height.to_string(), format!("{:08X}", f.color)];
                e.style = f.style;
                e.compact = compact;
            }
            EditKind::Resource(_) => {
                e.options = std::iter::once(String::new())
                    .chain(resources.iter().cloned())
                    .collect();
                e.choice = if start.is_empty() {
                    0
                } else {
                    pick(&mut e.options, &start)
                };
            }
        }
        e
    }

    /// Hat der Editor Texteingabe im fokussierten Feld?
    pub fn text_field(&self) -> bool {
        match self.kind {
            EditKind::Font => self.focus < 3,
            EditKind::Number
            | EditKind::Text
            | EditKind::Name
            | EditKind::Color
            | EditKind::Binding
            | EditKind::List(_) => true,
            _ => false,
        }
    }

    /// Zahl der fokussierbaren Felder.
    pub fn field_count(&self) -> usize {
        match self.kind {
            EditKind::Font => 7,
            _ if !self.fields.is_empty() => self.fields.len(),
            _ => 1,
        }
    }

    /// Ergebnis der Eingabe oder Begründung der Ablehnung.
    pub fn output(&self) -> Result<Output, String> {
        let int = |s: &str, label: &str| -> Result<i32, String> {
            s.trim()
                .parse::<i32>()
                .map_err(|_| trf("err.int", &[("field", label)]))
        };
        match &self.kind {
            EditKind::Number => Ok(Output::Set(int(&self.fields[0], &self.label)?.to_string())),
            EditKind::Text => Ok(Output::Set(self.fields[0].clone())),
            EditKind::Name => {
                edit::valid_name(self.fields[0].trim()).map_err(|k| tr(k).to_owned())?;
                Ok(Output::Set(self.fields[0].trim().to_owned()))
            }
            EditKind::Bool | EditKind::Enum(_) => self
                .options
                .get(self.choice)
                .map(|v| Output::Set(v.clone()))
                .ok_or_else(|| tr("err.choice").to_owned()),
            EditKind::Resource(_) => match self.options.get(self.choice) {
                Some(v) if v.is_empty() => Ok(Output::Remove),
                Some(v) => Ok(Output::Set(v.clone())),
                None => Err(tr("err.choice").to_owned()),
            },
            EditKind::Color => parse_hex_color(&self.fields[0])
                .map(|c| Output::Set(c.to_string()))
                .ok_or_else(|| tr("err.color").to_owned()),
            EditKind::List(labels) => {
                let mut out = Vec::new();
                for (f, l) in self.fields.iter().zip(labels) {
                    let v = int(f, tr(l))?;
                    if self.key.attr == "anchors" && !(0..=1).contains(&v) {
                        return Err(trf("err.anchor", &[("field", tr(l))]));
                    }
                    if (self.key.attr == "Size" || self.key.label().to_lowercase().contains("size"))
                        && v < 0
                    {
                        return Err(trf("err.negative", &[("field", tr(l))]));
                    }
                    out.push(v.to_string());
                }
                Ok(Output::Set(out.join(",")))
            }
            EditKind::Binding => {
                for (i, k) in [
                    (0, "lbl.target_pin"),
                    (1, "lbl.source"),
                    (2, "lbl.source_pin"),
                ] {
                    if self.fields[i].trim().is_empty() {
                        return Err(trf("err.binding_empty", &[("field", tr(k))]));
                    }
                }
                let ex = self.fields[3].trim();
                if !ex.is_empty() {
                    if let Err(e) = jam_skin_engine::expr::Expression::parse(ex) {
                        let col = ex[..e.pos.min(ex.len())].chars().count() + 1;
                        return Err(trf(
                            "err.expression",
                            &[("column", &col.to_string()), ("error", &e.message)],
                        ));
                    }
                }
                Ok(Output::Binding(self.fields.clone()))
            }
            EditKind::Font => {
                let name = self.fields[0].trim();
                if name.is_empty() || name.contains(',') && self.compact {
                    return Err(tr("err.font_name").to_owned());
                }
                let height = int(&self.fields[1], tr("font.size"))?;
                if height == 0 {
                    return Err(tr("err.font_size").to_owned());
                }
                let color =
                    parse_hex_color(&self.fields[2]).ok_or_else(|| tr("err.color").to_owned())?;
                Ok(Output::Font(FontValue {
                    name: name.to_owned(),
                    height,
                    color,
                    style: self.style,
                }))
            }
        }
    }

    /// Prüfen und Begründung merken; liefert das Ergebnis bei gültiger Eingabe.
    pub fn validate(&mut self) -> Option<Output> {
        match self.output() {
            Ok(o) => {
                self.error = None;
                Some(o)
            }
            Err(e) => {
                self.error = Some(e);
                None
            }
        }
    }

    /// Farbe der Palette übernehmen.
    pub fn set_color(&mut self, argb: u32) {
        match self.kind {
            EditKind::Color => self.fields[0] = format!("{argb:08X}"),
            EditKind::Font => self.fields[2] = format!("{argb:08X}"),
            _ => {}
        }
    }

    /// Aktuelle Farbe (Farbfeld), wenn lesbar.
    pub fn color(&self) -> Option<u32> {
        match self.kind {
            EditKind::Color => parse_hex_color(&self.fields[0]),
            EditKind::Font => parse_hex_color(&self.fields[2]),
            _ => None,
        }
    }

    /// Taste. Liefert `true`, wenn sich die Eingabe geändert hat (dann prüfen/übernehmen).
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, shift: bool) -> bool {
        let n = self.field_count();
        match k {
            Some(Key::Tab) => {
                self.focus = if shift {
                    (self.focus + n - 1) % n
                } else {
                    (self.focus + 1) % n
                };
                false
            }
            Some(Key::Up) | Some(Key::Down) if !self.options.is_empty() => {
                let up = k == Some(Key::Up);
                let len = self.options.len();
                self.choice = if up {
                    self.choice.saturating_sub(1)
                } else {
                    (self.choice + 1).min(len - 1)
                };
                true
            }
            // Pos1/Ende in Auswahllisten (Z3: neu importierte Ressourcen stehen am Ende)
            Some(Key::Home) | Some(Key::End) if !self.options.is_empty() => {
                self.choice = if k == Some(Key::Home) {
                    0
                } else {
                    self.options.len() - 1
                };
                true
            }
            Some(Key::Up) | Some(Key::Down) if self.kind == EditKind::Number => {
                let d = if k == Some(Key::Up) { 1 } else { -1 };
                match self.fields[0].trim().parse::<i32>() {
                    Ok(v) => {
                        self.fields[0] = v.saturating_add(d).to_string();
                        true
                    }
                    Err(_) => false,
                }
            }
            Some(Key::Space) if self.kind == EditKind::Font && self.focus >= 3 => {
                let i = self.focus - 3;
                self.style[i] = !self.style[i];
                true
            }
            Some(Key::Space) if self.kind == EditKind::Bool => {
                self.choice = 1 - self.choice.min(1);
                true
            }
            Some(Key::Backspace) if self.text_field() => {
                let f = self.focus_field();
                f.pop().is_some()
            }
            _ => match text {
                Some(t) if self.text_field() => {
                    self.focus_field().push_str(t);
                    true
                }
                _ => false,
            },
        }
    }

    fn focus_field(&mut self) -> &mut String {
        let i = self.focus.min(self.fields.len().saturating_sub(1));
        &mut self.fields[i]
    }

    /// Ressourcen-Art des Verweises.
    pub fn res_kind(&self) -> Option<ResKind> {
        match self.kind {
            EditKind::Resource(k) => Some(k),
            _ => None,
        }
    }
}

/// Palette des einfachen Farbwählers (ARGB, deckend; letzte Zeile Grautöne).
pub const PALETTE: [u32; 24] = [
    0xFFC0_392B,
    0xFFE6_7E22,
    0xFFF1_C40F,
    0xFF2E_CC71,
    0xFF1A_BC9C,
    0xFF34_98DB,
    0xFF29_80B9,
    0xFF8E_44AD,
    0xFFE9_1E63,
    0xFF79_5548,
    0xFF60_7D8B,
    0xFF00_7ACC,
    0xFF80_0000,
    0xFF00_8000,
    0xFF00_0080,
    0xFF80_8000,
    0xFF00_8080,
    0xFF80_0080,
    0xFF00_0000,
    0xFF40_4040,
    0xFF80_8080,
    0xFFC0_C0C0,
    0xFFF0_F0F0,
    0xFFFF_FFFF,
];

#[cfg(test)]
mod tests;
