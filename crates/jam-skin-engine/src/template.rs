//! Textvorlagen gebundener Textanzeigen (`skin-templates.md` §1 und §4, `skin-text.md` §1.2
//! v0.7): `%v` (gelieferter Wert) und `%time(Teile;Trenner;Schalter)`. Andere Makros ergeben
//! vorerst leeren Text (Rückfrage 69).

/// Wert, den eine Quelle einer Textanzeige liefert (`DisplayValue`).
#[derive(Debug, Clone, PartialEq)]
pub enum TextValue {
    /// Text.
    Text(String),
    /// Ganzzahl (Dezimalschreibweise).
    Number(i64),
    /// Zeitdauer in Millisekunden. `days`: Grundform mit Tagen `DD:HH:MM:SS` statt `HH:MM:SS`.
    Time {
        /// Millisekunden.
        ms: u64,
        /// Grundform mit Tagen.
        days: bool,
    },
}

impl TextValue {
    /// Grundform ohne Vorlage (und für `%v`): Zeiten `HH:MM:SS` bzw. `DD:HH:MM:SS`.
    pub fn display(&self) -> String {
        match self {
            TextValue::Text(t) => t.clone(),
            TextValue::Number(n) => n.to_string(),
            TextValue::Time { ms, days } => {
                format_time(*ms, if *days { "DHMS" } else { "HMS" }, ":", false)
            }
        }
    }
}

/// `%time` nach `skin-templates.md` §4: `parts` aus D, H, M, S, Z (Millisekunden), `sep`
/// zwischen D/H/M/S, vor Millisekunden immer `.`; die größte Einheit läuft nicht über.
/// `suppress` (Schalter `Z`): führende Teile mit 0 entfallen, mindestens die letzten zwei
/// Teile ohne Millisekunden bleiben (Rückfrage 69 b), der erste hat keine führende Null.
pub fn format_time(ms: u64, parts: &str, sep: &str, suppress: bool) -> String {
    const UNITS: [(char, u64); 5] = [
        ('D', 86_400_000),
        ('H', 3_600_000),
        ('M', 60_000),
        ('S', 1000),
        ('Z', 1),
    ];
    let wanted: Vec<(char, u64)> = UNITS
        .iter()
        .copied()
        .filter(|(c, _)| parts.to_ascii_uppercase().contains(*c))
        .collect();
    if wanted.is_empty() {
        return String::new();
    }
    let mut rest = ms;
    let mut values: Vec<(char, u64)> = Vec::new();
    for (c, unit) in &wanted {
        values.push((*c, rest / unit));
        rest %= unit;
    }
    let main: Vec<(char, u64)> = values.iter().copied().filter(|(c, _)| *c != 'Z').collect();
    let millis = values.iter().find(|(c, _)| *c == 'Z').map(|v| v.1);
    let mut start = 0;
    if suppress {
        let keep = main.len().min(2);
        while start + keep < main.len() && main[start].1 == 0 {
            start += 1;
        }
    }
    let mut out = String::new();
    for (k, (_, v)) in main[start..].iter().enumerate() {
        if k > 0 {
            out.push_str(sep);
        }
        if suppress && k == 0 {
            out.push_str(&v.to_string());
        } else {
            out.push_str(&format!("{v:02}"));
        }
    }
    if let Some(z) = millis {
        if !out.is_empty() {
            out.push('.');
        }
        out.push_str(&format!("{z:03}"));
    }
    out
}

/// Setzt `template` mit dem Wert `value` ein: `%v` → Grundform, `%time(…)` → Zeit (nur bei
/// Zeitwerten, sonst leer), andere Makros → leer, sonst wörtlich. Ein `%` ohne folgenden
/// Buchstaben oder Ziffer bleibt stehen.
pub fn render(template: &str, value: &TextValue) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '%' || !chars.get(i + 1).is_some_and(|c| c.is_ascii_alphanumeric()) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() && chars[j].is_ascii_alphanumeric() {
            j += 1;
        }
        let name: String = chars[i + 1..j].iter().collect();
        let mut args: Option<String> = None;
        if chars.get(j) == Some(&'(') {
            // Argumente bis zur passenden Klammer
            let mut depth = 0;
            let mut k = j;
            while k < chars.len() {
                match chars[k] {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            if k >= chars.len() {
                // ohne Schluss: wörtlich (Testfall 5 aus skin-templates.md)
                out.extend(&chars[i..]);
                break;
            }
            args = Some(chars[j + 1..k].iter().collect());
            j = k + 1;
        }
        if name.eq_ignore_ascii_case("v") && args.is_none() {
            out.push_str(&value.display());
        } else if name.eq_ignore_ascii_case("time") {
            if let TextValue::Time { ms, .. } = value {
                let a = args.unwrap_or_default();
                let mut f = a.split(';');
                let parts = f.next().unwrap_or("");
                let sep = f.next().unwrap_or(":");
                let suppress = f.next().is_some_and(|s| s.trim().eq_ignore_ascii_case("Z"));
                out.push_str(&format_time(*ms, parts, sep, suppress));
            }
        }
        i = j;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `skin-templates.md` Testfall 2: Beispiele aus §4.
    #[test]
    fn time_examples() {
        let t = |h: u64, m: u64, s: u64, z: u64| ((h * 60 + m) * 60 + s) * 1000 + z;
        assert_eq!(format_time(t(0, 0, 34, 0), "HMS", ":", false), "00:00:34");
        assert_eq!(
            format_time(t(0, 0, 34, 307), "MSZ", ":", false),
            "00:34.307"
        );
        assert_eq!(format_time(t(0, 0, 34, 0), "HMS", ":", true), "0:34");
        assert_eq!(format_time(t(0, 20, 43, 0), "HMS", ":", true), "20:43");
        assert_eq!(format_time(t(1, 5, 21, 0), "HMS", ":", true), "1:05:21");
        assert_eq!(format_time(t(1, 5, 21, 0), "MS", ":", false), "65:21");
        assert_eq!(
            format_time(t(1, 5, 21, 851), "MSZ", ":", false),
            "65:21.851"
        );
        assert_eq!(format_time(0, "HMS", ":", true), "0:00");
        assert_eq!(format_time(0, "DHMS", ":", false), "00:00:00:00");
    }

    #[test]
    fn render_v_and_time() {
        let zero = TextValue::Time { ms: 0, days: false };
        assert_eq!(render("pv=[%v]", &zero), "pv=[00:00:00]");
        assert_eq!(render("a %time(HMS;:;Z) b", &zero), "a 0:00 b");
        assert_eq!(render("T=[%T]", &zero), "T=[]");
        assert_eq!(render("100%", &zero), "100%");
        assert_eq!(render("%IF(", &zero), "%IF(");
        assert_eq!(render("%v", &TextValue::Number(0)), "0");
    }
}
