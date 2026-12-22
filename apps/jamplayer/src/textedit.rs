//! Einfache Texteingabe (V2, Dateiinfo): Text mit Schreibmarke und Markierung, ein- oder
//! mehrzeilig. Positionen sind Byte-Indizes an Zeichengrenzen.

/// Inhalt eines Eingabefelds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextEdit {
    pub text: String,
    /// Schreibmarke
    pub cursor: usize,
    /// Anfang der Markierung (das andere Ende ist die Schreibmarke)
    pub anchor: Option<usize>,
    /// Zeilenumbrüche erlaubt
    pub multiline: bool,
    /// Bildlauf: waagerecht in Pixeln (einzeilig) bzw. erste sichtbare Zeile (mehrzeilig)
    pub scroll: i32,
}

impl TextEdit {
    /// Feld mit `text`, Schreibmarke am Ende.
    pub fn new(text: &str, multiline: bool) -> TextEdit {
        let text = if multiline {
            text.replace("\r\n", "\n")
        } else {
            text.replace(['\r', '\n'], " ")
        };
        TextEdit {
            cursor: text.len(),
            text,
            anchor: None,
            multiline,
            scroll: 0,
        }
    }

    /// Markierter Bereich (Anfang, Ende), nicht leer.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        (a != self.cursor).then(|| (a.min(self.cursor), a.max(self.cursor)))
    }

    /// Markierter Text (leer ohne Markierung).
    pub fn selected_text(&self) -> String {
        self.selection()
            .map(|(a, b)| self.text[a..b].to_owned())
            .unwrap_or_default()
    }

    fn prev(&self, i: usize) -> usize {
        self.text[..i]
            .char_indices()
            .next_back()
            .map_or(0, |(k, _)| k)
    }

    fn next(&self, i: usize) -> usize {
        self.text[i..]
            .chars()
            .next()
            .map_or(self.text.len(), |c| i + c.len_utf8())
    }

    /// Schreibmarke nach `i` setzen; `extend` = Markierung erweitern.
    pub fn move_to(&mut self, i: usize, extend: bool) {
        let i = self.clamp(i);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = i;
    }

    /// Nächste Zeichengrenze bei oder vor `i`.
    fn clamp(&self, i: usize) -> usize {
        let mut i = i.min(self.text.len());
        while !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    /// Alles markieren.
    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.cursor = self.text.len();
    }

    /// Markierten Text löschen; `true`, wenn etwas markiert war.
    pub fn delete_selection(&mut self) -> bool {
        let Some((a, b)) = self.selection() else {
            self.anchor = None;
            return false;
        };
        self.text.replace_range(a..b, "");
        self.cursor = a;
        self.anchor = None;
        true
    }

    /// Text an der Schreibmarke einfügen (ersetzt die Markierung). Einzeilig werden
    /// Zeilenumbrüche zu Leerzeichen.
    pub fn insert(&mut self, s: &str) {
        self.delete_selection();
        let s = if self.multiline {
            s.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            s.replace("\r\n", " ").replace(['\r', '\n'], " ")
        };
        self.text.insert_str(self.cursor, &s);
        self.cursor += s.len();
    }

    /// Rücktaste.
    pub fn backspace(&mut self) {
        if !self.delete_selection() && self.cursor > 0 {
            let p = self.prev(self.cursor);
            self.text.replace_range(p..self.cursor, "");
            self.cursor = p;
        }
    }

    /// Entf.
    pub fn delete(&mut self) {
        if !self.delete_selection() && self.cursor < self.text.len() {
            let n = self.next(self.cursor);
            self.text.replace_range(self.cursor..n, "");
        }
    }

    /// ←; ohne `extend` springt eine Markierung an ihren Anfang.
    pub fn left(&mut self, extend: bool) {
        match self.selection() {
            Some((a, _)) if !extend => self.move_to(a, false),
            _ => self.move_to(self.prev(self.cursor), extend),
        }
    }

    /// →; ohne `extend` springt eine Markierung an ihr Ende.
    pub fn right(&mut self, extend: bool) {
        match self.selection() {
            Some((_, b)) if !extend => self.move_to(b, false),
            _ => self.move_to(self.next(self.cursor), extend),
        }
    }

    /// Anfang der Zeile von `i`.
    fn line_start(&self, i: usize) -> usize {
        self.text[..i].rfind('\n').map_or(0, |k| k + 1)
    }

    /// Ende der Zeile von `i`.
    fn line_end(&self, i: usize) -> usize {
        self.text[i..].find('\n').map_or(self.text.len(), |k| i + k)
    }

    /// Pos1: Zeilenanfang.
    pub fn home(&mut self, extend: bool) {
        self.move_to(self.line_start(self.cursor), extend);
    }

    /// Ende: Zeilenende.
    pub fn end(&mut self, extend: bool) {
        self.move_to(self.line_end(self.cursor), extend);
    }

    /// Zeile, Spalte (in Zeichen) der Schreibmarke.
    pub fn line_col(&self) -> (usize, usize) {
        let start = self.line_start(self.cursor);
        let line = self.text[..start].matches('\n').count();
        (line, self.text[start..self.cursor].chars().count())
    }

    /// Position in Zeile `line` (0-basiert) an Spalte `col` (Zeichen, am Zeilenende begrenzt).
    pub fn index_at(&self, line: usize, col: usize) -> usize {
        let mut start = 0;
        for _ in 0..line {
            match self.text[start..].find('\n') {
                Some(k) => start += k + 1,
                None => return self.text.len(),
            }
        }
        let end = self.line_end(start);
        self.text[start..end]
            .char_indices()
            .nth(col)
            .map_or(end, |(k, _)| start + k)
    }

    /// ↑ (mehrzeilig): gleiche Spalte eine Zeile höher.
    pub fn up(&mut self, extend: bool) {
        let (l, c) = self.line_col();
        let i = if l == 0 { 0 } else { self.index_at(l - 1, c) };
        self.move_to(i, extend);
    }

    /// ↓ (mehrzeilig): gleiche Spalte eine Zeile tiefer.
    pub fn down(&mut self, extend: bool) {
        let (l, c) = self.line_col();
        let lines = self.text.matches('\n').count();
        let i = if l >= lines {
            self.text.len()
        } else {
            self.index_at(l + 1, c)
        };
        self.move_to(i, extend);
    }

    /// Zeilen (mehrzeilig) mit ihrem Anfang.
    pub fn lines(&self) -> Vec<(usize, &str)> {
        let mut out = Vec::new();
        let mut start = 0;
        for l in self.text.split('\n') {
            out.push((start, l));
            start += l.len() + 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_delete_select() {
        let mut t = TextEdit::new("Hallo", false);
        assert_eq!(t.cursor, 5);
        t.insert(" Welt");
        assert_eq!(t.text, "Hallo Welt");
        t.left(false);
        t.left(true);
        t.left(true);
        assert_eq!(t.selected_text(), "el");
        t.insert("ä");
        assert_eq!(t.text, "Hallo Wät");
        t.backspace();
        assert_eq!(t.text, "Hallo Wt");
        t.home(false);
        t.delete();
        assert_eq!(t.text, "allo Wt");
        t.select_all();
        t.insert("Neu\nZeile");
        assert_eq!(t.text, "Neu Zeile", "einzeilig: Umbruch wird Leerzeichen");
        t.end(true);
        assert_eq!(t.selection(), None);
        t.home(true);
        assert_eq!(t.selected_text(), "Neu Zeile");
        t.right(false);
        assert_eq!((t.cursor, t.anchor), (9, None));
    }

    #[test]
    fn multiline_navigation() {
        let mut t = TextEdit::new("eins\nzwei drei\nx", true);
        assert_eq!(t.line_col(), (2, 1));
        t.up(false);
        assert_eq!(t.line_col(), (1, 1));
        t.end(false);
        t.up(false);
        assert_eq!(t.line_col(), (0, 4), "am Zeilenende begrenzt");
        t.down(true);
        assert_eq!(t.selected_text(), "\nzwei");
        t.insert("\n");
        assert_eq!(t.text, "eins\n drei\nx");
        assert_eq!(t.lines().len(), 3);
        t.down(false);
        t.down(false);
        assert_eq!(t.cursor, t.text.len());
    }
}
