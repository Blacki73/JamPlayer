//! Datumsangaben als Zeitpunkt vergleichen (BUG-104, 0.14.2).
//!
//! `Entry::date` ist Text aus Tags, Podcast-Feeds (`pubDate`, RFC 822/2822) oder eigener Form
//! (`JJJJ-MM-TT HH:MM`). Sortiert wird nach dem Zeitpunkt, nicht nach dem Text: sonst stünde
//! z. B. „Mon, 30 Nov 2026“ vor „Tue, 01 Dec 2026“ nur wegen des Wochentags.

use std::cmp::Ordering;

/// Tage seit 1970-01-01 für ein Datum des gregorianischen Kalenders.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn month_of(name: &str) -> Option<u32> {
    let n = name.get(..3)?.to_ascii_lowercase();
    let k = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ]
    .iter()
    .position(|m| *m == n)?;
    Some(k as u32 + 1)
}

/// Zeitzone als Abstand zu UTC in Sekunden (`+0100`, `+01:00`, `Z`, Namen nach RFC 822 und
/// einige gängige wie `CET`).
fn zone_of(z: &str) -> Option<i64> {
    let z = z.trim();
    let named = match z.to_ascii_uppercase().as_str() {
        "" | "Z" | "UT" | "UTC" | "GMT" => Some(0),
        "EDT" => Some(-4),
        "EST" | "CDT" => Some(-5),
        "CST" | "MDT" => Some(-6),
        "MST" | "PDT" => Some(-7),
        "PST" => Some(-8),
        "CET" | "BST" | "MEZ" => Some(1),
        "CEST" | "MESZ" | "EET" => Some(2),
        "EEST" => Some(3),
        _ => None,
    };
    if let Some(h) = named {
        return Some(h * 3600);
    }
    let (sign, rest) = match z.as_bytes().first()? {
        b'+' => (1, &z[1..]),
        b'-' => (-1, &z[1..]),
        _ => return None,
    };
    let digits: String = rest.chars().filter(char::is_ascii_digit).collect();
    if digits.len() != 4 || rest.len() > 5 {
        return None;
    }
    let h: i64 = digits[..2].parse().ok()?;
    let m: i64 = digits[2..].parse().ok()?;
    Some(sign * (h * 3600 + m * 60))
}

/// `HH:MM[:SS]` als Sekunden des Tages.
fn time_of(t: &str) -> Option<i64> {
    let mut it = t.split(':');
    let h: i64 = it.next()?.trim().parse().ok()?;
    let m: i64 = it.next()?.trim().parse().ok()?;
    let s: i64 = match it.next() {
        Some(s) => s.trim().split('.').next()?.parse().ok()?,
        None => 0,
    };
    (it.next().is_none() && h < 24 && m < 60 && s <= 60).then_some(h * 3600 + m * 60 + s)
}

fn valid(y: i64, m: u32, d: u32) -> bool {
    (1..=12).contains(&m) && (1..=31).contains(&d) && (0..=9999).contains(&y)
}

/// ISO-Form: `JJJJ`, `JJJJ-MM`, `JJJJ-MM-TT`, mit Uhrzeit (` ` oder `T`) und Zone.
fn iso(s: &str) -> Option<i64> {
    let (date, rest) = match s.find(['T', ' ']) {
        Some(i) => (&s[..i], s[i + 1..].trim()),
        None => (s, ""),
    };
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    if date.len() < 4 || !date[..4].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let m: u32 = parts.next().map_or(Some(1), |p| p.parse().ok())?;
    let d: u32 = parts.next().map_or(Some(1), |p| p.parse().ok())?;
    if parts.next().is_some() || !valid(y, m, d) {
        return None;
    }
    let mut secs = days_from_civil(y, m, d) * 86_400;
    if !rest.is_empty() {
        // Uhrzeit, danach Zone (`Z`, `+01:00`, `+0100`)
        let cut = rest[1..]
            .find(['Z', 'z', '+', '-', ' '])
            .map_or(rest.len(), |i| i + 1);
        secs += time_of(&rest[..cut])?;
        secs -= zone_of(&rest[cut..])?;
    }
    Some(secs)
}

/// RFC 822/2822: `[Wtg,] T Mon JJJJ HH:MM[:SS] [Zone]` (Wochentag wird nicht geprüft).
fn rfc2822(s: &str) -> Option<i64> {
    let s = s.split_once(',').map_or(s, |(_, r)| r).trim();
    let mut it = s.split_whitespace();
    let d: u32 = it.next()?.parse().ok()?;
    let m = month_of(it.next()?)?;
    let y: i64 = it.next()?.parse().ok()?;
    let y = if y < 100 {
        y + if y < 50 { 2000 } else { 1900 }
    } else {
        y
    };
    if !valid(y, m, d) {
        return None;
    }
    let mut secs = days_from_civil(y, m, d) * 86_400;
    if let Some(t) = it.next() {
        secs += time_of(t)?;
        secs -= zone_of(it.next().unwrap_or(""))?;
    }
    Some(secs)
}

/// `TT.MM.JJJJ` (deutsche Schreibweise).
fn dotted(s: &str) -> Option<i64> {
    let mut it = s.split('.');
    let d: u32 = it.next()?.trim().parse().ok()?;
    let m: u32 = it.next()?.trim().parse().ok()?;
    let y: i64 = it.next()?.trim().get(..4)?.parse().ok()?;
    valid(y, m, d).then(|| days_from_civil(y, m, d) * 86_400)
}

/// Zeitpunkt (Unix-Sekunden, UTC) einer Datumsangabe; `None`, wenn sie keiner bekannten Form
/// folgt.
pub fn date_key(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    iso(s).or_else(|| rfc2822(s)).or_else(|| dotted(s))
}

/// Zwei Datumsangaben vergleichen: erkannte nach dem Zeitpunkt (vor nicht erkannten), sonst
/// nach dem Text.
pub fn date_cmp(a: &str, b: &str) -> Ordering {
    match (date_key(a), date_key(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => crate::playlist::natural_cmp(a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_compare_as_points_in_time() {
        let base = days_from_civil(2026, 12, 1) * 86_400;
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(date_key("2026-12-01"), Some(base));
        assert_eq!(date_key("2026-12-01 10:00"), Some(base + 36_000));
        assert_eq!(date_key("2026-12-01T10:00:00+01:00"), Some(base + 32_400));
        assert_eq!(date_key("2026-12-01T10:00:00Z"), Some(base + 36_000));
        assert_eq!(
            date_key("Tue, 01 Dec 2026 10:00:00 +0100"),
            Some(base + 32_400)
        );
        assert_eq!(date_key("01 Dec 2026 10:00 GMT"), Some(base + 36_000));
        assert_eq!(
            date_key("Tuesday, 1 December 2026 10:00:00 CET"),
            Some(base + 32_400)
        );
        assert_eq!(date_key("01.12.2026"), Some(base));
        assert_eq!(date_key("2026"), Some(days_from_civil(2026, 1, 1) * 86_400));
        assert_eq!(date_key("irgendwann"), None);
        // Text sortiert nach dem Wochentag falsch, der Zeitpunkt richtig
        let mon = "Mon, 30 Nov 2026 08:00:00 GMT";
        let tue = "Tue, 01 Dec 2026 10:00:00 +0100";
        assert_eq!(mon.cmp(tue), Ordering::Less);
        assert_eq!(
            date_cmp("Sun, 06 Dec 2026 08:00:00 GMT", tue),
            Ordering::Greater
        );
        assert_eq!(date_cmp(mon, tue), Ordering::Less);
        // erkannte vor nicht erkannten
        assert_eq!(date_cmp("2026-01-01", "irgendwann"), Ordering::Less);
    }
}
