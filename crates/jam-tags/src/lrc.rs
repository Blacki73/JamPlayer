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

/// Text für die Anzeige: bei LRC ohne Zeitmarken und Kennungszeilen, sonst unverändert.
pub fn display_text(text: &str) -> String {
    if !is_lrc(text) {
        return text.to_owned();
    }
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let (n, rest) = leading_times(line);
        if n == 0 {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') && is_id_tag(&t[1..t.len() - 1]) {
                continue;
            }
        }
        out.push(strip_word_times(rest.trim_start()).trim_end().to_owned());
    }
    // Leerzeilen am Anfang (nach den Kennungen) entfallen
    let first = out.iter().position(|l| !l.is_empty()).unwrap_or(out.len());
    out.drain(..first);
    out.join("\n")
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
}
