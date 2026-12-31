//! BUG-127 (`skin-kompatibilitaet.md` K4, `skin-templates.md` §5): BB-Codes in Textanzeigen
//! (`TextDisplay`, `TextDisplayEx`): `[b]`, `[i]`, `[u]`, `[s]`, `[color=RRGGBB]` (mit oder ohne
//! `#`, auch `AARRGGBB`), `[backcolor=…]` (gelesen, nicht gezeichnet), `[url=Adresse]…[/url]`
//! – ohne Beachtung der Groß-/Kleinschreibung, verschachtelbar, ein offener Code gilt bis zum
//! Textende. Unbekannte Codes bleiben wörtlich stehen.
//!
//! Verweise zeichnen sich in `FontColorForHyperlinks` (sonst der Schriftfarbe) und
//! unterstrichen. `Layout` = MultiLine bricht an Wortgrenzen in die Breite um, `AutoSize`
//! csHeight passt die Höhe an die Zeilen an. Ein Klick auf einen Verweis (`HitTestByText`)
//! löst `OnHyperlinkClick` aus; ohne Handler öffnet eine Adresse über den Player
//! ([`crate::ActionHandler::open_url`]). Ein leerer `[url=]` ruft nur den Handler.

use jam_render::Rect;

use super::{Form, NodeKind};
use crate::props;
use crate::resources::ColorRef;
use crate::text::{self, HAlign, TextLayout, TextStyle, VAlign};

/// Ein Abschnitt mit einheitlicher Formatierung.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RichSeg {
    /// Text
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Farbe (ARGB), `None` = Schriftfarbe
    pub color: Option<u32>,
    /// Verweis (`[url=…]`), auch leer
    pub link: Option<String>,
    /// Hintergrundfarbe (`[backcolor=…]`, Antwort 558)
    pub backcolor: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct State {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    color: Option<u32>,
    link: Option<String>,
    backcolor: Option<u32>,
}

fn parse_color(v: &str) -> Option<u32> {
    let h = v.trim().trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(0xFF00_0000 | n),
        8 => Some(n),
        _ => None,
    }
}

const TAGS: [&str; 7] = ["b", "i", "u", "s", "color", "backcolor", "url"];

/// Zerlegt `text` nach BB-Codes; `None`, wenn kein bekannter Code vorkommt.
pub fn parse_bb(text: &str) -> Option<Vec<RichSeg>> {
    let mut out: Vec<RichSeg> = Vec::new();
    let mut stack: Vec<(String, State)> = Vec::new();
    let mut cur = State::default();
    let mut buf = String::new();
    let mut any = false;
    let mut rest = text;
    let flush = |buf: &mut String, cur: &State, out: &mut Vec<RichSeg>| {
        if !buf.is_empty() {
            out.push(RichSeg {
                text: std::mem::take(buf),
                bold: cur.bold,
                italic: cur.italic,
                underline: cur.underline,
                strike: cur.strike,
                color: cur.color,
                link: cur.link.clone(),
                backcolor: cur.backcolor,
            });
        }
    };
    while let Some(open) = rest.find('[') {
        buf.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            buf.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let inner = &after[..close];
        let (closing, body) = match inner.strip_prefix('/') {
            Some(b) => (true, b),
            None => (false, inner),
        };
        let (name, value) = match body.split_once('=') {
            Some((n, v)) => (n.trim(), Some(v)),
            None => (body.trim(), None),
        };
        let lname = name.to_ascii_lowercase();
        if !TAGS.contains(&lname.as_str()) {
            buf.push('[');
            rest = after;
            continue;
        }
        any = true;
        flush(&mut buf, &cur, &mut out);
        if closing {
            if let Some(k) = stack.iter().rposition(|(n, _)| *n == lname) {
                cur = stack[k].1.clone();
                stack.truncate(k);
            }
        } else {
            stack.push((lname.clone(), cur.clone()));
            match lname.as_str() {
                "b" => cur.bold = true,
                "i" => cur.italic = true,
                "u" => cur.underline = true,
                "s" => cur.strike = true,
                "color" => {
                    if let Some(c) = value.and_then(parse_color) {
                        cur.color = Some(c);
                    }
                }
                "url" => cur.link = Some(value.unwrap_or_default().trim().to_owned()),
                "backcolor" => {
                    if let Some(c) = value.and_then(parse_color) {
                        cur.backcolor = Some(c);
                    }
                }
                _ => {}
            }
        }
        rest = &after[close + 1..];
    }
    buf.push_str(rest);
    flush(&mut buf, &cur, &mut out);
    any.then_some(out)
}

/// Gesetzter Abschnitt einer Textanzeige mit BB-Codes.
pub(crate) struct RichPiece {
    pub text: String,
    pub layout: TextLayout,
    pub link: Option<String>,
    pub rect: Rect,
    /// Hintergrundfarbe des Abschnitts (`[backcolor]`)
    pub backcolor: Option<u32>,
}

impl Form {
    /// Ist Objekt `i` eine Textanzeige (`TextDisplay`, `TextDisplayEx`)?
    fn is_text_display(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.kind == NodeKind::Control
            && (n.class.eq_ignore_ascii_case("TextDisplay")
                || n.class.eq_ignore_ascii_case("TextDisplayEx"))
    }

    /// `Layout` = MultiLine (Umbruch an Wortgrenzen).
    fn is_multiline(&self, i: usize) -> bool {
        props::value(&self.nodes[i].properties, "Layout")
            .is_some_and(|v| v.to_ascii_lowercase().contains("multiline"))
    }

    fn rich_base_style(&self, i: usize) -> TextStyle {
        let n = &self.nodes[i];
        let f = self.text_font_of(i);
        let halign = props::value(&n.properties, "Alignment")
            .and_then(HAlign::parse)
            .unwrap_or(HAlign::Left);
        let valign = props::value(&n.properties, "AlignmentVertical")
            .and_then(VAlign::parse)
            .unwrap_or(VAlign::Center);
        let mut st = self.make_style(&f, halign, valign);
        st.mono_hinting = true;
        st
    }

    /// Farbe der Verweise (`FontColorForHyperlinks`), sonst `None`.
    fn hyperlink_color(&self, i: usize) -> Option<u32> {
        props::find(&self.nodes[i].properties, "FontColorForHyperlinks")
            .and_then(|p| ColorRef::parse_property(p, &mut Vec::new()))
            .and_then(|c| self.resources.resolve_color(&c))
            .filter(|c| c >> 24 != 0)
    }

    /// Abschnitte des Texts `txt` von Objekt `i` mit BB-Codes, gesetzt im Rechteck `rect`
    /// (Breite für den Umbruch); `None` ohne BB-Codes bzw. für andere Klassen.
    pub(crate) fn rich_pieces(&self, i: usize, txt: &str, rect: Rect) -> Option<Vec<RichPiece>> {
        self.rich_pieces_in(i, txt, rect, self.nodes[i].rect)
    }

    /// Wie [`Form::rich_pieces`], beschnitten auf `clip`.
    fn rich_pieces_in(
        &self,
        i: usize,
        txt: &str,
        rect: Rect,
        clip: Rect,
    ) -> Option<Vec<RichPiece>> {
        if !self.is_text_display(i) {
            return None;
        }
        let segs = parse_bb(txt)?;
        let base = self.rich_base_style(i);
        let link_color = self.hyperlink_color(i);
        let multi = self.is_multiline(i);
        let lh = text::line_height(&self.fonts, &base).unwrap_or(14).max(1);
        let style_of = |s: &RichSeg| {
            let mut st = base.clone();
            st.halign = HAlign::Left;
            st.valign = VAlign::Center;
            st.shadow = None;
            st.bold |= s.bold;
            st.italic |= s.italic;
            st.underline |= s.underline || s.link.is_some();
            st.strikeout |= s.strike;
            if let Some(c) = s.color {
                st.color = c;
            } else if let (Some(_), Some(c)) = (&s.link, link_color) {
                st.color = c;
            }
            st
        };
        let width = |st: &TextStyle, t: &str| -> i32 {
            if t.trim().is_empty() {
                let with = text::drawn_width(&self.fonts, st, &format!("x{t}x")).unwrap_or(0);
                let without = text::drawn_width(&self.fonts, st, "xx").unwrap_or(0);
                (with - without).max(0)
            } else {
                text::drawn_width(&self.fonts, st, t).unwrap_or(0)
            }
        };
        // Wörter mit Formatierung; Zeilen nach Umbruch
        type Tok = (String, usize, i32);
        let mut lines: Vec<Vec<Tok>> = vec![Vec::new()];
        let mut line_w = 0;
        for (k, s) in segs.iter().enumerate() {
            let st = style_of(s);
            let mut parts: Vec<String> = Vec::new();
            for ch in s.text.chars() {
                let space = ch == ' ';
                match parts.last_mut() {
                    _ if ch == '\n' => parts.push("\n".into()),
                    Some(p) if p != "\n" && (p.starts_with(' ') == space) => p.push(ch),
                    _ => parts.push(ch.to_string()),
                }
            }
            for p in parts {
                if p == "\n" {
                    lines.push(Vec::new());
                    line_w = 0;
                    continue;
                }
                let w = width(&st, &p);
                let blank = p.trim().is_empty();
                let cur = lines.last_mut().unwrap();
                if multi && !blank && !cur.is_empty() && line_w + w > rect.w {
                    while cur.last().is_some_and(|(t, _, _)| t.trim().is_empty()) {
                        cur.pop();
                    }
                    lines.push(Vec::new());
                    line_w = 0;
                }
                let wrapped = lines.len() > 1;
                let cur = lines.last_mut().unwrap();
                if blank && cur.is_empty() && wrapped {
                    continue;
                }
                cur.push((p, k, w));
                line_w += w;
            }
        }
        let total_h = lh * lines.len() as i32;
        let top = match base.valign {
            VAlign::Top => rect.y,
            VAlign::Bottom => rect.bottom() - total_h,
            VAlign::Center => rect.y + (rect.h - total_h).div_euclid(2),
        };
        let mut out = Vec::new();
        for (row, toks) in lines.iter().enumerate() {
            let w: i32 = toks
                .iter()
                .rev()
                .skip_while(|(t, _, _)| t.trim().is_empty())
                .map(|(_, _, w)| *w)
                .sum();
            let mut x = match base.halign {
                HAlign::Left => rect.x,
                HAlign::Center => rect.x + (rect.w - w).div_euclid(2),
                HAlign::Right => rect.right() - w,
            };
            let y = top + row as i32 * lh;
            for (t, k, tw) in toks {
                if !t.trim().is_empty() {
                    let st = style_of(&segs[*k]);
                    let r = Rect::new(x, y, (*tw).max(1) + 2, lh);
                    if let Some(l) = text::layout_text_in(&self.fonts, &st, t, r, clip, clip) {
                        out.push(RichPiece {
                            text: t.clone(),
                            layout: l,
                            link: segs[*k].link.clone(),
                            rect: Rect::new(x, y, *tw, lh),
                            backcolor: segs[*k].backcolor,
                        });
                    }
                }
                x += tw;
            }
        }
        Some(out)
    }

    /// Höhe des Texts von Objekt `i` mit BB-Codes bei Breite `w` (Zeilen × Zeilenhöhe), für
    /// `AutoSize` csHeight bei MultiLine; `None` sonst.
    pub(crate) fn rich_height(&self, i: usize, w: i32) -> Option<i32> {
        let auto_h = props::value(&self.nodes[i].properties, "AutoSize").is_some_and(|v| {
            v.split(',').any(|x| {
                let x = x.trim();
                x.eq_ignore_ascii_case("csHeight") || x.eq_ignore_ascii_case("True")
            })
        });
        if !auto_h || !self.is_multiline(i) {
            return None;
        }
        let txt = self.text_of(i)?;
        let area = Rect::new(0, 0, w, 1 << 16);
        let pieces = self.rich_pieces_in(i, &txt, area, area)?;
        let base = self.rich_base_style(i);
        let lh = text::line_height(&self.fonts, &base).unwrap_or(14).max(1);
        let rows = pieces
            .iter()
            .map(|p| p.rect.y)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            .max(1);
        Some(lh * rows as i32)
    }

    /// Flächen der Abschnitte mit `[backcolor]` (Rechteck, Farbe) in Objekt `i`.
    pub(crate) fn rich_backgrounds(&self, i: usize) -> Vec<(Rect, u32)> {
        let Some(txt) = self.text_of(i) else {
            return Vec::new();
        };
        self.rich_pieces(i, &txt, self.text_rect(i))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| p.backcolor.map(|c| (p.rect, c)))
            .collect()
    }

    /// Verweis unter (`x`, `y`) in der Textanzeige `i`; `None` sonst. `HitTestByText` = True
    /// (bzw. ohne Angabe): nur der Text des Verweises; False (Antwort 558): das ganze Rechteck
    /// des Elements nimmt den Klick für den ersten Verweis an.
    pub fn hyperlink_at(&self, i: usize, x: i32, y: i32) -> Option<String> {
        let txt = self.text_of(i)?;
        let pieces = self.rich_pieces(i, &txt, self.text_rect(i))?;
        let by_text = props::value(&self.nodes[i].properties, "HitTestByText")
            .and_then(props::parse_bool)
            .unwrap_or(true);
        if !by_text {
            return self.nodes[i]
                .rect
                .contains(x, y)
                .then(|| pieces.into_iter().find_map(|p| p.link))
                .flatten();
        }
        pieces
            .into_iter()
            .find(|p| p.link.is_some() && p.rect.contains(x, y))
            .and_then(|p| p.link)
    }

    /// Klick auf einen Verweis in Objekt `i`: `OnHyperlinkClick`, sonst die Adresse öffnen.
    /// Liefert, ob etwas geschah.
    pub(crate) fn hyperlink_click(&mut self, i: usize, link: &str) -> bool {
        let name = self.nodes[i].name.clone().unwrap_or_default();
        let has_handler = props::value(&self.nodes[i].properties, "OnHyperlinkClick")
            .is_some_and(|h| !h.trim().is_empty());
        if has_handler {
            use crate::script::{Obj, Value};
            let args = crate::script::args_object(vec![
                ("URL".to_owned(), Value::Str(link.to_owned())),
                ("Handled".to_owned(), Value::Bool(false)),
            ]);
            let ran = match self.run_element_event_value(&name, "HyperlinkClick", args.clone()) {
                Ok(ran) => ran,
                Err(e) => {
                    self.report_runtime(e);
                    false
                }
            };
            if ran {
                self.relayout();
            }
            // Antwort 558: `Arguments.Set('Handled', True)` unterdrückt das Öffnen der Adresse
            let handled = match &args {
                Value::Obj(Obj::Args(l)) => l.borrow().iter().any(|(n, v)| {
                    n.eq_ignore_ascii_case("Handled") && v.to_bool().unwrap_or(false)
                }),
                _ => false,
            };
            if handled || link.is_empty() {
                return ran;
            }
            return self.actions.as_ref().is_some_and(|a| a.open_url(link)) || ran;
        }
        if link.is_empty() {
            return false;
        }
        self.actions.as_ref().is_some_and(|a| a.open_url(link))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bb_codes_case_insensitive_nested_unclosed() {
        let s = parse_bb("a [B][i]x[/I][/b] [color=FFFFFF]w[/color] [URL=]old[/url] [q]").unwrap();
        type Row<'a> = (&'a str, bool, bool, Option<u32>, Option<&'a str>);
        let t: Vec<Row> = s
            .iter()
            .map(|r| {
                (
                    r.text.as_str(),
                    r.bold,
                    r.italic,
                    r.color,
                    r.link.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            t,
            [
                ("a ", false, false, None, None),
                ("x", true, true, None, None),
                (" ", false, false, None, None),
                ("w", false, false, Some(0xFFFF_FFFF), None),
                (" ", false, false, None, None),
                ("old", false, false, None, Some("")),
                (" [q]", false, false, None, None),
            ]
        );
        // ohne Schluss-Code bis zum Ende; `#` und AARRGGBB
        let s = parse_bb("[COLOR=#80112233]x y").unwrap();
        assert_eq!(s[0].color, Some(0x8011_2233));
        assert_eq!(s[0].text, "x y");
        assert!(parse_bb("ohne [Codes]").is_none());
    }
}
