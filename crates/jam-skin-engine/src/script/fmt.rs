//! Formatierung und Datum (`skin-script-runtime.md` §4.4, §4.6): `Format`, `FormatFloat`,
//! `FormatDateTime`, `FormatMaskText`, `URLEscape`, `TDateTime` (Tage seit 30.12.1899).
//! Formatbeschreiber nach der öffentlichen Delphi-Dokumentation, kulturunabhängig (`.` als
//! Dezimal-, `,` als Tausendertrennzeichen, englische Monats- und Tagesnamen).

use super::value::{float_to_str, round_half_even, Value};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

// ------------------------------------------------------------------------- Datum

/// Tage vom 1.1.1970 für ein Kalenderdatum (proleptisch gregorianisch).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Tage zwischen 30.12.1899 und 1.1.1970.
const DELPHI_EPOCH: i64 = 25_569;

/// Schaltjahr?
pub fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Tage im Monat.
pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(y) => 29,
        2 => 28,
        _ => 0,
    }
}

/// `EncodeDate`; `None` bei ungültigem Datum.
pub fn encode_date(y: i64, m: i64, d: i64) -> Option<f64> {
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some((days_from_civil(y, m, d) + DELPHI_EPOCH) as f64)
}

/// `EncodeTime`; `None` bei ungültiger Zeit.
pub fn encode_time(h: i64, mi: i64, s: i64, ms: i64) -> Option<f64> {
    if !(0..24).contains(&h)
        || !(0..60).contains(&mi)
        || !(0..60).contains(&s)
        || !(0..1000).contains(&ms)
    {
        return None;
    }
    Some(((h * 3600 + mi * 60 + s) * 1000 + ms) as f64 / 86_400_000.0)
}

/// `DecodeDate`: (Jahr, Monat, Tag).
pub fn decode_date(dt: f64) -> (i64, i64, i64) {
    civil_from_days(dt.floor() as i64 - DELPHI_EPOCH)
}

/// `DecodeTime`: (Stunde, Minute, Sekunde, Millisekunde).
pub fn decode_time(dt: f64) -> (i64, i64, i64, i64) {
    let ms = ((dt - dt.floor()) * 86_400_000.0).round() as i64;
    let ms = ms.clamp(0, 86_399_999);
    (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// `DayOfWeek`: 1 = Sonntag … 7 = Samstag (Delphi-Konvention).
pub fn day_of_week(dt: f64) -> i64 {
    // 30.12.1899 war ein Samstag
    (dt.floor() as i64 + 6).rem_euclid(7) + 1
}

/// Jetzt als `TDateTime` (UTC; die Zeitzone ist [UNBESTÄTIGT]).
pub fn now() -> f64 {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    DELPHI_EPOCH as f64 + d.as_secs_f64() / 86_400.0
}

/// `FormatDateTime` (Delphi-Beschreiber: `yyyy yy mmmm mmm mm m dddd ddd dd d hh h nn n ss s
/// zzz z am/pm ampm c`, Text in `"…"` oder `'…'`).
pub fn format_date_time(fmt: &str, dt: f64) -> String {
    let (y, mo, d) = decode_date(dt);
    let (h, mi, s, ms) = decode_time(dt);
    let ampm =
        fmt.to_ascii_lowercase().contains("am/pm") || fmt.to_ascii_lowercase().contains("ampm");
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    let hour = if ampm { h12 } else { h };
    let chars: Vec<char> = fmt.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut last_was_hour = false;
    let run = |i: usize, c: char| {
        chars[i..]
            .iter()
            .take_while(|x| x.eq_ignore_ascii_case(&c))
            .count()
    };
    while i < chars.len() {
        let c = chars[i];
        let lc = c.to_ascii_lowercase();
        if c == '"' || c == '\'' {
            let end = chars[i + 1..]
                .iter()
                .position(|&x| x == c)
                .map_or(chars.len(), |p| i + 1 + p);
            out.extend(&chars[i + 1..end]);
            i = end + 1;
            continue;
        }
        let rest: String = chars[i..].iter().collect::<String>().to_ascii_lowercase();
        if rest.starts_with("am/pm") {
            out.push_str(if h < 12 { "am" } else { "pm" });
            i += 5;
            continue;
        }
        if rest.starts_with("ampm") {
            out.push_str(if h < 12 { "AM" } else { "PM" });
            i += 4;
            continue;
        }
        match lc {
            'y' => {
                let n = run(i, 'y');
                if n <= 2 {
                    out.push_str(&format!("{:02}", y % 100));
                } else {
                    out.push_str(&format!("{y:04}"));
                }
                i += n;
            }
            'm' => {
                let n = run(i, 'm');
                if last_was_hour && n <= 2 {
                    out.push_str(&if n == 2 {
                        format!("{mi:02}")
                    } else {
                        mi.to_string()
                    });
                } else {
                    let name = MONTHS[(mo - 1).clamp(0, 11) as usize];
                    out.push_str(&match n {
                        1 => mo.to_string(),
                        2 => format!("{mo:02}"),
                        3 => name[..3].to_owned(),
                        _ => name.to_owned(),
                    });
                }
                i += n;
            }
            'd' => {
                let n = run(i, 'd');
                let name = DAYS[(day_of_week(dt) - 1) as usize];
                out.push_str(&match n {
                    1 => d.to_string(),
                    2 => format!("{d:02}"),
                    3 => name[..3].to_owned(),
                    _ => name.to_owned(),
                });
                i += n;
            }
            'h' => {
                let n = run(i, 'h');
                out.push_str(&if n >= 2 {
                    format!("{hour:02}")
                } else {
                    hour.to_string()
                });
                i += n;
                last_was_hour = true;
                continue;
            }
            'n' => {
                let n = run(i, 'n');
                out.push_str(&if n >= 2 {
                    format!("{mi:02}")
                } else {
                    mi.to_string()
                });
                i += n;
            }
            's' => {
                let n = run(i, 's');
                out.push_str(&if n >= 2 {
                    format!("{s:02}")
                } else {
                    s.to_string()
                });
                i += n;
            }
            'z' => {
                let n = run(i, 'z');
                out.push_str(&if n >= 3 {
                    format!("{ms:03}")
                } else {
                    ms.to_string()
                });
                i += n;
            }
            'c' => {
                out.push_str(&format_date_time(DATE_FORMAT, dt));
                if dt.fract() != 0.0 {
                    out.push(' ');
                    out.push_str(&format_date_time(TIME_FORMAT, dt));
                }
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
                if c != ':' && !c.is_whitespace() {
                    last_was_hour = false;
                }
                continue;
            }
        }
        if lc != ':' {
            last_was_hour = false;
        }
    }
    out
}

/// Kurzes Datumsformat (Systemformat [UNBESTÄTIGT], JamPlayer: ISO).
pub const DATE_FORMAT: &str = "yyyy-mm-dd";
/// Zeitformat.
pub const TIME_FORMAT: &str = "hh:nn:ss";

/// `StrToDate` (`yyyy-mm-dd`, auch `dd.mm.yyyy`).
pub fn str_to_date(s: &str) -> Option<f64> {
    let t = s.trim();
    let parts: Vec<&str> = t.split(['-', '.', '/']).collect();
    let nums: Vec<i64> = parts
        .iter()
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    match (t.contains('-'), nums.as_slice()) {
        (true, [y, m, d]) => encode_date(*y, *m, *d),
        (false, [d, m, y]) => encode_date(*y, *m, *d),
        _ => None,
    }
}

/// `StrToTime` (`hh:nn[:ss[.zzz]]`).
pub fn str_to_time(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    let n = |k: usize| {
        parts
            .get(k)
            .map_or(Some(0), |p| p.trim().split('.').next()?.parse().ok())
    };
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let ms = parts
        .get(2)
        .and_then(|p| p.split_once('.'))
        .map_or(Some(0), |(_, z)| z.parse().ok())?;
    encode_time(n(0)?, n(1)?, n(2)?, ms)
}

/// `StrToDateTime` (Datum, Leerzeichen, Zeit; oder nur eines davon).
pub fn str_to_date_time(s: &str) -> Option<f64> {
    let t = s.trim();
    match t.split_once(' ') {
        Some((d, tm)) => Some(str_to_date(d)? + str_to_time(tm)?),
        None => str_to_date(t).or_else(|| str_to_time(t)),
    }
}

// ------------------------------------------------------------------------- Zahlen

fn group_thousands(int_part: &str) -> String {
    let (sign, digits) = match int_part.strip_prefix('-') {
        Some(d) => ("-", d),
        None => ("", int_part),
    };
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

/// `Format` mit Delphi-Beschreibern `%[index:][-][breite][.genauigkeit]typ`, Typen
/// `d u e f g n m p s x` und `%%`.
pub fn format(fmt: &str, args: &[Value]) -> Result<String, String> {
    let chars: Vec<char> = fmt.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut next_arg = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c != '%' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        if chars.get(i) == Some(&'%') {
            out.push('%');
            i += 1;
            continue;
        }
        let num = |i: &mut usize| -> Option<usize> {
            let start = *i;
            while *i < chars.len() && chars[*i].is_ascii_digit() {
                *i += 1;
            }
            (start < *i).then(|| chars[start..*i].iter().collect::<String>().parse().ok())?
        };
        // Index
        let save = i;
        if let Some(n) = num(&mut i) {
            if chars.get(i) == Some(&':') {
                next_arg = n;
                i += 1;
            } else {
                i = save;
            }
        }
        let left = chars.get(i) == Some(&'-');
        if left {
            i += 1;
        }
        let width = if chars.get(i) == Some(&'*') {
            i += 1;
            let w = args
                .get(next_arg)
                .ok_or("Format: Argument fehlt")?
                .to_int()?;
            next_arg += 1;
            Some(w.max(0) as usize)
        } else {
            num(&mut i)
        };
        let prec = if chars.get(i) == Some(&'.') {
            i += 1;
            if chars.get(i) == Some(&'*') {
                i += 1;
                let p = args
                    .get(next_arg)
                    .ok_or("Format: Argument fehlt")?
                    .to_int()?;
                next_arg += 1;
                Some(p.max(0) as usize)
            } else {
                Some(num(&mut i).unwrap_or(0))
            }
        } else {
            None
        };
        let ty = chars
            .get(i)
            .ok_or("Format: Typ fehlt")?
            .to_ascii_lowercase();
        i += 1;
        let arg = args
            .get(next_arg)
            .ok_or_else(|| format!("Format: Argument {next_arg} fehlt"))?;
        next_arg += 1;
        let mut s = match ty {
            'd' | 'u' => {
                let v = arg.to_int()?;
                let digits = v.unsigned_abs().to_string();
                let digits = match prec {
                    Some(p) if digits.len() < p => {
                        format!("{}{digits}", "0".repeat(p - digits.len()))
                    }
                    _ => digits,
                };
                if v < 0 {
                    format!("-{digits}")
                } else {
                    digits
                }
            }
            'x' => {
                let v = arg.to_int()?;
                let h = format!("{v:X}");
                match prec {
                    Some(p) if h.len() < p => format!("{}{h}", "0".repeat(p - h.len())),
                    _ => h,
                }
            }
            'f' => format!("{:.*}", prec.unwrap_or(2), arg.to_float()?),
            'n' | 'm' => {
                let s = format!("{:.*}", prec.unwrap_or(2), arg.to_float()?);
                let (ip, fp) = s
                    .split_once('.')
                    .map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
                match fp {
                    Some(f) => format!("{}.{f}", group_thousands(ip)),
                    None => group_thousands(ip),
                }
            }
            'e' => format_exp(arg.to_float()?, prec.unwrap_or(15)),
            'g' => {
                let v = arg.to_float()?;
                match prec {
                    Some(p) if p > 0 => {
                        let s = format!("{:.*e}", p - 1, v);
                        let back: f64 = s.parse().unwrap_or(v);
                        float_to_str(back)
                    }
                    _ => float_to_str(v),
                }
            }
            'p' => format!("{:08X}", arg.to_int()?),
            's' => {
                let s = arg.to_text();
                match prec {
                    Some(p) => s.chars().take(p).collect(),
                    None => s,
                }
            }
            other => return Err(format!("Format: unbekannter Typ „{other}“")),
        };
        if let Some(w) = width {
            let n = s.chars().count();
            if n < w {
                let pad = " ".repeat(w - n);
                s = if left {
                    format!("{s}{pad}")
                } else {
                    format!("{pad}{s}")
                };
            }
        }
        out.push_str(&s);
    }
    Ok(out)
}

/// Exponentialform nach Delphi `%e`: `d.ddd…E+ddd` mit `prec` signifikanten Stellen.
fn format_exp(v: f64, prec: usize) -> String {
    let p = prec.clamp(1, 18);
    let s = format!("{:.*e}", p - 1, v);
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let sign = if e < 0 { '-' } else { '+' };
    format!("{m}E{sign}{:03}", e.abs())
}

/// `FormatFloat` mit Bildzeichen `0 # . , E+ E-` und Abschnitten `positiv;negativ;null`; Text
/// in Anführungszeichen wird übernommen.
pub fn format_float(pic: &str, v: f64) -> String {
    let sections: Vec<&str> = pic.split(';').collect();
    let (section, v, neg_section) = if v < 0.0 && sections.len() >= 2 && !sections[1].is_empty() {
        (sections[1], -v, true)
    } else if v == 0.0 && sections.len() >= 3 && !sections[2].is_empty() {
        (sections[2], v, false)
    } else {
        (sections[0], v, false)
    };
    if section.is_empty() {
        return float_to_str(v);
    }
    // Text vor, zwischen und nach den Platzhaltern
    let chars: Vec<char> = section.chars().collect();
    let mut prefix = String::new();
    let mut suffix = String::new();
    let mut body = String::new();
    let mut i = 0;
    let mut in_body = false;
    let mut after = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            let end = chars[i + 1..]
                .iter()
                .position(|&x| x == c)
                .map_or(chars.len(), |p| i + 1 + p);
            let lit: String = chars[i + 1..end.min(chars.len())].iter().collect();
            if after || in_body {
                suffix.push_str(&lit);
                after = true;
            } else {
                prefix.push_str(&lit);
            }
            i = end + 1;
            continue;
        }
        let is_pic = matches!(c, '0' | '#' | '.' | ',')
            || ((c == 'E' || c == 'e') && matches!(chars.get(i + 1), Some('+') | Some('-')));
        if is_pic && !after {
            in_body = true;
            body.push(c);
            if c == 'E' || c == 'e' {
                body.push(chars[i + 1]);
                i += 1;
            }
        } else if in_body {
            after = true;
            suffix.push(c);
        } else {
            prefix.push(c);
        }
        i += 1;
    }
    let (mant_pic, exp_pic) = match body.find(['E', 'e']) {
        Some(k) => (&body[..k], Some(&body[k..])),
        None => (body.as_str(), None),
    };
    let (ip, fp) = mant_pic.split_once('.').unwrap_or((mant_pic, ""));
    let thousands = ip.contains(',');
    let min_int = ip.chars().filter(|&c| c == '0').count();
    let max_dec = fp.chars().filter(|&c| c == '0' || c == '#').count();
    let min_dec = fp.chars().take_while(|&c| c == '0').count();
    let (mut val, exp_text) = match exp_pic {
        Some(ep) => {
            let e = if v == 0.0 {
                0
            } else {
                v.abs().log10().floor() as i32 - (min_int.max(1) as i32 - 1)
            };
            let digits = ep[2..].chars().filter(|&c| c == '0').count().max(1);
            let sign = if e < 0 {
                "-"
            } else if ep.as_bytes()[1] == b'+' {
                "+"
            } else {
                ""
            };
            (
                v / 10f64.powi(e),
                Some(format!(
                    "{}{sign}{:0digits$}",
                    &ep[..1],
                    e.abs(),
                    digits = digits
                )),
            )
        }
        None => (v, None),
    };
    let scale = 10f64.powi(max_dec as i32);
    val = round_half_away(val * scale) / scale;
    let mut s = format!("{:.*}", max_dec, val.abs());
    if max_dec > min_dec {
        // überzählige Nullen bis min_dec entfernen
        let (a, b) = s
            .split_once('.')
            .map_or((s.clone(), String::new()), |(a, b)| {
                (a.to_owned(), b.to_owned())
            });
        let mut b = b;
        while b.len() > min_dec && b.ends_with('0') {
            b.pop();
        }
        s = if b.is_empty() { a } else { format!("{a}.{b}") };
    }
    let (mut a, b) = s.split_once('.').map_or((s.clone(), None), |(a, b)| {
        (a.to_owned(), Some(b.to_owned()))
    });
    if a == "0" && min_int == 0 {
        a.clear();
    }
    while a.len() < min_int {
        a.insert(0, '0');
    }
    if thousands {
        a = group_thousands(&a);
    }
    let mut num = match b {
        Some(b) => format!("{a}.{b}"),
        None => a,
    };
    if let Some(e) = exp_text {
        num.push_str(&e);
    }
    let sign = if val < 0.0 && !neg_section && num.chars().any(|c| c.is_ascii_digit() && c != '0') {
        "-"
    } else {
        ""
    };
    format!("{prefix}{sign}{num}{suffix}")
}

fn round_half_away(v: f64) -> f64 {
    let r = v.round();
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

/// `Round` von Delphi (zur geraden Zahl bei .5).
pub fn delphi_round(v: f64) -> f64 {
    round_half_even(v)
}

/// `FormatMaskText` (Delphi-Eingabemaske): Platzhalter `L l A a C c 0 9 #` nehmen der Reihe
/// nach Zeichen aus `value`, `\` nimmt das nächste Zeichen wörtlich, `> < !` werden
/// übergangen, alles andere ist wörtlich. Abschnitte `Maske;Speichern;Leerzeichen`: fehlende
/// Zeichen werden durch das Leerzeichen (Vorgabe `_`) ersetzt [UNBESTÄTIGT].
pub fn format_mask_text(mask: &str, value: &str) -> String {
    let mut parts = mask.rsplitn(3, ';').collect::<Vec<_>>();
    parts.reverse();
    let (m, blank) = if parts.len() == 3 {
        (parts[0], parts[2].chars().next().unwrap_or('_'))
    } else {
        (mask, '_')
    };
    let mut src = value.chars();
    let mut out = String::new();
    let mut chars = m.chars();
    let mut upper = None;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            }
            '>' => upper = Some(true),
            '<' => {
                upper = if upper == Some(false) {
                    None
                } else {
                    Some(false)
                }
            }
            '!' => {}
            'L' | 'l' | 'A' | 'a' | 'C' | 'c' | '0' | '9' | '#' => {
                let ch = src.next().unwrap_or(blank);
                let ch = match upper {
                    Some(true) => ch.to_ascii_uppercase(),
                    Some(false) => ch.to_ascii_lowercase(),
                    None => ch,
                };
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out
}

/// `URLEscape`: Prozentkodierung aller Zeichen außer `A–Z a–z 0–9 - . _ ~` (UTF-8).
pub fn url_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
