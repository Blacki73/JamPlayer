//! Zeitgestempelte Liedtexte im LRC-Format (W5, JamPlayer-Festlegung, Antwort 230): für die
//! Anzeige werden die Zeitmarken ausgeblendet; der gespeicherte Text bleibt unverändert.
//!
//! Erkannt wird ein Text als LRC, wenn mindestens eine Zeile mit einer Zeitmarke
//! `[mm:ss]`, `[mm:ss.xx]` oder `[mm:ss:xx]` beginnt. Dann gilt für jede Zeile:
//! - führende Zeitmarken (auch mehrere hintereinander) entfallen;
//! - Zeilen, die nur aus einer Kennung `[name:wert]` bestehen (`ar`, `ti`, `al`, `by`,
//!   `offset`, `length`, `re`, `ve`, `au`, `#` …), entfallen ganz;
//! - Wortmarken `<mm:ss.xx>` innerhalb der Zeile entfallen;
//! - Leerraum am Zeilenanfang nach den Marken entfällt.
//!
//! Synchroner Liedtext (X5): [`parse`] liefert zum Anzeigetext die Zeitmarken je Zeile
//! ([`Synced`]). Eine Zeile mit mehreren Marken gilt zu jeder dieser Zeiten; die Anzeige
//! behält die Reihenfolge der Datei (die Zeile steht einmal da). `[offset:±ms]` verschiebt alle
//! Marken: positiv = Text früher (Zeit = Marke − Versatz, nicht unter 0). Nachkommastellen:
//! eine = Zehntel, zwei = Hundertstel, drei = Tausendstel. Zeilen ohne gültige Marke (auch
//! kaputte wie `[00:1x]`) bleiben als Text ohne Zeit stehen.

/// Ist `s` eine Zeitmarke `mm:ss`, `mm:ss.xx` oder `mm:ss:xx` (ohne Klammern)?
fn is_time(s: &str) -> bool {
    let Some((m, rest)) = s.split_once(':') else {
        return false;
    };
    let (sec, frac) = match rest.find(['.', ':']) {
        Some(k) => (&rest[..k], Some(&rest[k + 1..])),
        None => (rest, None),
    };
    let digits = |t: &str, max: usize| {
        !t.is_empty() && t.len() <= max && t.bytes().all(|b| b.is_ascii_digit())
    };
    digits(m, 3) && digits(sec, 2) && frac.is_none_or(|f| digits(f, 3))
}

/// Ist `s` eine Kennung `name:wert` (ohne Klammern), deren Name aus Buchstaben bzw. `#`
/// besteht?
fn is_id_tag(s: &str) -> bool {
    s.split_once(':').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic() || c == '#')
    })
}

/// Zeitmarken am Anfang von `line` abtrennen: (Anzahl Marken, Rest).
fn leading_times(line: &str) -> (usize, &str) {
    let mut rest = line.trim_start();
    let mut n = 0;
    while let Some(inner) = rest.strip_prefix('[') {
        let Some(end) = inner.find(']') else {
            break;
        };
        if !is_time(&inner[..end]) {
            break;
        }
        n += 1;
        rest = &inner[end + 1..];
    }
    (n, rest)
}

/// Enthält `text` LRC-Zeitmarken?
pub fn is_lrc(text: &str) -> bool {
    text.lines().any(|l| leading_times(l).0 > 0)
}

/// Wortmarken `<mm:ss.xx>` entfernen.
fn strip_word_times(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(k) = rest.find('<') {
        let tail = &rest[k + 1..];
        match tail.find('>') {
            Some(e) if is_time(&tail[..e]) => {
                out.push_str(&rest[..k]);
                rest = &tail[e + 1..];
            }
            _ => {
                out.push_str(&rest[..=k]);
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Zeitmarke `mm:ss[.f]` bzw. `mm:ss:ff` in Millisekunden.
fn time_ms(s: &str) -> Option<u64> {
    if !is_time(s) {
        return None;
    }
    let (m, rest) = s.split_once(':')?;
    let (sec, frac) = match rest.find(['.', ':']) {
        Some(k) => (&rest[..k], &rest[k + 1..]),
        None => (rest, ""),
    };
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        _ => frac.parse::<u64>().ok()?,
    };
    Some(m.parse::<u64>().ok()? * 60_000 + sec.parse::<u64>().ok()? * 1000 + frac_ms)
}

/// Alle Zeitmarken am Anfang von `line` in Millisekunden.
fn leading_times_ms(line: &str) -> Vec<u64> {
    let mut rest = line.trim_start();
    let mut out = Vec::new();
    while let Some(inner) = rest.strip_prefix('[') {
        let Some(end) = inner.find(']') else {
            break;
        };
        let Some(t) = time_ms(&inner[..end]) else {
            break;
        };
        out.push(t);
        rest = &inner[end + 1..];
    }
    out
}

/// `[offset:±ms]`-Zeile: Versatz in Millisekunden.
fn offset_of(line: &str) -> Option<i64> {
    let t = line.trim();
    let inner = t.strip_prefix('[')?.strip_suffix(']')?;
    let (name, v) = inner.split_once(':')?;
    if !name.trim().eq_ignore_ascii_case("offset") {
        return None;
    }
    let v = v.trim();
    let v = v.strip_prefix('+').unwrap_or(v);
    v.parse::<i64>().ok()
}

/// Liedtext mit Zeitbezug (X5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Synced {
    /// Anzeigetext (Zeilen durch `\n` getrennt)
    pub text: String,
    /// (Zeit in ms, Zeile des Anzeigetexts ab 0), nach Zeit sortiert
    pub times: Vec<(u64, usize)>,
}

impl Synced {
    /// Hat der Text Zeitmarken?
    pub fn is_timed(&self) -> bool {
        !self.times.is_empty()
    }

    /// Aktuelle Zeile zur Wiedergabeposition `pos_ms`: die Zeile der letzten Marke, die nicht
    /// nach `pos_ms` liegt; `None` vor der ersten Marke oder ohne Marken. Bei gleicher Zeit
    /// gilt die zuletzt in der Datei stehende Zeile.
    pub fn current_line(&self, pos_ms: u64) -> Option<usize> {
        let n = self.times.partition_point(|&(t, _)| t <= pos_ms);
        n.checked_sub(1).map(|k| self.times[k].1)
    }

    /// Früheste Zeit der Zeile `line` (Sprungziel beim Klick); `None` ohne Marke.
    pub fn line_time(&self, line: usize) -> Option<u64> {
        self.times
            .iter()
            .filter(|&&(_, l)| l == line)
            .map(|&(t, _)| t)
            .min()
    }

    /// Aus Einträgen (Zeit in ms, Text) eines ID3-`SYLT`-Rahmens: ein Eintrag je Zeile; fängt
    /// mindestens ein Eintrag mit einem Zeilenumbruch an, gelten Einträge ohne Umbruch als
    /// Fortsetzung der vorigen Zeile (Silben), die Zeile gilt ab ihrem ersten Eintrag.
    pub fn from_entries(entries: &[(u64, String)]) -> Synced {
        let syllables = entries.iter().any(|(_, t)| t.starts_with(['\n', '\r']));
        let mut lines: Vec<(u64, String)> = Vec::new();
        for (t, text) in entries {
            let starts_line = text.starts_with(['\n', '\r']);
            let clean: String = text.chars().filter(|c| *c != '\r').collect();
            let clean = clean.trim_start_matches('\n');
            match lines.last_mut() {
                Some((_, l)) if syllables && !starts_line => l.push_str(clean),
                _ => lines.push((*t, clean.to_owned())),
            }
        }
        // Zeilenumbrüche im Text eines Eintrags werden zu Leerzeichen (eine Zeile je Eintrag)
        let shown: Vec<String> = lines
            .iter()
            .map(|(_, l)| l.replace('\n', " ").trim().to_owned())
            .collect();
        let mut times: Vec<(u64, usize)> = lines
            .iter()
            .enumerate()
            .map(|(k, (t, _))| (*t, k))
            .collect();
        times.sort_by_key(|&(t, k)| (t, k));
        Synced {
            text: shown.join("\n"),
            times,
        }
    }
}

/// Text für die Anzeige mit Zeitmarken je Zeile (X5): bei LRC ohne Zeitmarken und
/// Kennungszeilen, sonst unverändert ohne Zeiten.
pub fn parse(text: &str) -> Synced {
    if !is_lrc(text) {
        return Synced {
            text: text.to_owned(),
            times: Vec::new(),
        };
    }
    let offset = text.lines().find_map(offset_of).unwrap_or(0);
    let mut out: Vec<String> = Vec::new();
    let mut stamps: Vec<(u64, usize)> = Vec::new();
    for line in text.lines() {
        let (n, rest) = leading_times(line);
        if n == 0 {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') && is_id_tag(&t[1..t.len() - 1]) {
                continue;
            }
        }
        for t in leading_times_ms(line) {
            let t = (t as i64 - offset).max(0) as u64;
            stamps.push((t, out.len()));
        }
        out.push(strip_word_times(rest.trim_start()).trim_end().to_owned());
    }
    // Leerzeilen am Anfang (nach den Kennungen) entfallen
    let first = out.iter().position(|l| !l.is_empty()).unwrap_or(out.len());
    out.drain(..first);
    let mut times: Vec<(u64, usize)> = stamps
        .into_iter()
        .filter(|&(_, k)| k >= first)
        .map(|(t, k)| (t, k - first))
        .collect();
    times.sort_by_key(|&(t, k)| (t, k));
    Synced {
        text: out.join("\n"),
        times,
    }
}

/// Text für die Anzeige: bei LRC ohne Zeitmarken und Kennungszeilen, sonst unverändert.
pub fn display_text(text: &str) -> String {
    parse(text).text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_unchanged() {
        let t = "Erste Zeile\n[Refrain]\nZweite: Zeile\n";
        assert!(!is_lrc(t));
        assert_eq!(display_text(t), t);
    }

    #[test]
    fn strips_times_and_id_tags() {
        let t = "[ar:Jemand]\n[ti:Ein Lied]\n[offset:+200]\n[00:01.00]Erste Zeile\n\
                 [00:05.50][01:10.00] Zweite Zeile\n[00:09]\n[00:12:30]Dritte <00:13.00>Wort\n\
                 [Refrain]\nSchluss";
        assert!(is_lrc(t));
        assert_eq!(
            display_text(t),
            "Erste Zeile\nZweite Zeile\n\nDritte Wort\n[Refrain]\nSchluss"
        );
    }

    #[test]
    fn only_real_times_count() {
        assert!(is_time("00:01"));
        assert!(is_time("100:01.123"));
        assert!(is_time("1:02:03"));
        assert!(!is_time("ar:x"));
        assert!(!is_time("00:1x"));
        assert!(!is_lrc("[ar:Jemand]\nText"));
        // spitze Klammern ohne Zeit bleiben
        assert_eq!(display_text("[00:01]a <b> c"), "a <b> c");
    }

    #[test]
    fn times_and_fractions() {
        assert_eq!(time_ms("01:02"), Some(62_000));
        assert_eq!(time_ms("01:02.5"), Some(62_500));
        assert_eq!(time_ms("01:02.50"), Some(62_500));
        assert_eq!(time_ms("01:02.505"), Some(62_505));
        assert_eq!(time_ms("01:02:07"), Some(62_070));
        assert_eq!(time_ms("100:00"), Some(6_000_000));
        assert_eq!(time_ms("ar:x"), None);
    }

    #[test]
    fn parse_with_several_times_and_offset() {
        let t = "[ar:Jemand]\n[offset:+500]\n\n[00:01.00]Eins\n[00:05.00][00:20.00]Refrain\n\
                 [00:10.00]Zwei <00:11.00>Wort\n[00:1x]kaputt\nohne Zeit\n[00:00.20]Anfang";
        let s = parse(t);
        assert_eq!(
            s.text,
            "Eins\nRefrain\nZwei Wort\n[00:1x]kaputt\nohne Zeit\nAnfang"
        );
        // Versatz +500: alles 0,5 s früher, nicht unter 0
        assert_eq!(
            s.times,
            vec![(0, 5), (500, 0), (4_500, 1), (9_500, 2), (19_500, 1)]
        );
        assert!(s.is_timed());
        assert_eq!(s.line_time(1), Some(4_500));
        assert_eq!(s.line_time(3), None);
    }

    #[test]
    fn negative_offset_and_unsorted() {
        let s = parse("[offset:-250]\n[00:03.00]B\n[00:01.00]A");
        assert_eq!(s.text, "B\nA");
        assert_eq!(s.times, vec![(1_250, 1), (3_250, 0)]);
        // ungültiger Versatz zählt nicht
        assert_eq!(parse("[offset:abc]\n[00:01]A").times, vec![(1_000, 0)]);
    }

    #[test]
    fn current_line_by_position() {
        let s = parse("[00:01]A\n[00:03]B\n[00:03]C\n[00:06]A2\n[00:02][00:08]D");
        assert_eq!(s.current_line(0), None);
        assert_eq!(s.current_line(999), None);
        assert_eq!(s.current_line(1_000), Some(0));
        assert_eq!(s.current_line(2_500), Some(4));
        // gleiche Zeit: die spätere Zeile der Datei
        assert_eq!(s.current_line(3_000), Some(2));
        assert_eq!(s.current_line(7_999), Some(3));
        // nach dem Zurückspulen wieder früher
        assert_eq!(s.current_line(8_000), Some(4));
        assert_eq!(s.current_line(1_500), Some(0));
        assert_eq!(parse("Text").current_line(5_000), None);
        assert_eq!(Synced::default().current_line(0), None);
    }

    #[test]
    fn sylt_entries() {
        let e = |v: &[(u64, &str)]| -> Vec<(u64, String)> {
            v.iter().map(|(t, s)| (*t, s.to_string())).collect()
        };
        // ein Eintrag je Zeile
        let s = Synced::from_entries(&e(&[(1_000, "Eins"), (500, "Null"), (2_000, "Zwei\r\n")]));
        assert_eq!(s.text, "Eins\nNull\nZwei");
        assert_eq!(s.times, vec![(500, 1), (1_000, 0), (2_000, 2)]);
        // Silben: neue Zeile nur mit Umbruch am Anfang
        let s = Synced::from_entries(&e(&[
            (0, "Ein"),
            (300, "mal "),
            (600, "\nZwei"),
            (900, "te"),
        ]));
        assert_eq!(s.text, "Einmal\nZweite");
        assert_eq!(s.times, vec![(0, 0), (600, 1)]);
    }
}
