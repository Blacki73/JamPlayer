//! Textvorlagen gebundener Textanzeigen (`skin-templates.md` v0.3 §1–§4, `skin-text.md` §1.2
//! v0.7): `%v` (gelieferter Wert), `%time(Teile;Trenner;Schalter)`, die Funktionsmakros aus §2/§3
//! und für Titeldaten (`prvPlayingFileInfo.FileInfo`) die Kurz- und Langformen aus §3.
//!
//! - **Titeldaten** ([`TextValue::FileInfo`]): Ein unbekanntes Makro beendet die Ausgabe (§3
//!   v0.3, auch `%v`). Der Name reicht bis zum ersten Zeichen, das kein Buchstabe und keine
//!   Ziffer ist, und muss ganz bekannt sein: `%Rating` ist Bewertung, `%Codec` unbekannt
//!   (nicht `%C` + „odec“), Rückfrage 129.
//! - **Andere Werte:** Makros ohne Wert ergeben leeren Text (Rückfrage 69), wie bisher.
//! - Funktionsmakros ohne Umsetzung (`%Format`, `%Today`, `%Random`, `%Transliterate` …)
//!   ergeben leeren Text (Rückfrage 129).

use crate::playback::TrackData;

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
    /// Restzeit (`skin-data-providers.md` §11): Grundform `-HH:MM:SS`, bei 0 ohne Vorzeichen.
    Remaining {
        /// Millisekunden.
        ms: u64,
    },
    /// Titeldaten der laufenden Datei (`prvPlayingFileInfo.FileInfo`), für die Makros aus
    /// `skin-templates.md` §3.
    FileInfo(Box<TrackData>),
}

impl TextValue {
    /// Grundform ohne Vorlage (und für `%v`): Zeiten `HH:MM:SS` bzw. `DD:HH:MM:SS`. Titeldaten
    /// ohne Vorlage: leer [UNBESTÄTIGT, Rückfrage 129].
    pub fn display(&self) -> String {
        match self {
            TextValue::Text(t) => t.clone(),
            TextValue::Number(n) => n.to_string(),
            TextValue::Time { ms, days } => {
                format_time(*ms, if *days { "DHMS" } else { "HMS" }, ":", false)
            }
            TextValue::Remaining { ms } => signed(*ms, format_time(*ms, "HMS", ":", false)),
            TextValue::FileInfo(_) => String::new(),
        }
    }
}

fn signed(ms: u64, s: String) -> String {
    if ms >= 1000 {
        format!("-{s}")
    } else {
        s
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

/// Namen der Wert-Makros für Titeldaten (§3), Kurz- und Langformen.
const VALUE_MACROS: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "L",
    "M",
    "R",
    "S",
    "T",
    "Y",
    "Album",
    "AlbumArtist",
    "Artist",
    "BitDepth",
    "Bitrate",
    "BPM",
    "Channels",
    "Comment",
    "Composer",
    "DiskNumber",
    "Duration",
    "Genre",
    "Index",
    "Lyricist",
    "Mood",
    "Publisher",
    "SampleRate",
    "Title",
    "Total",
    "TrackNumber",
    "Year",
    "LastPlayDate",
    "LastPlayTime",
    "Mark",
    "PlayCount",
    "Rating",
    "FileCreatedDate",
    "FileCreatedTime",
    "FileCreatedDateAndTime",
    "FileModifiedDate",
    "FileModifiedTime",
    "FileModifiedDateAndTime",
    "FileDir",
    "FileParentDir",
    "FileFormat",
    "FileName",
    "FileSize",
    "Custom",
    // BUG-131 (Antwort 561): Benutzervorlagen 4 und 5 mit Vorgaben aus der Anzeige von M5;
    // BUG-132: 1–3 (skin-templates.md, Nachtrag 2026-12-31)
    "UserTemplate1",
    "UserTemplate2",
    "UserTemplate3",
    "UserTemplate4",
    "UserTemplate5",
];

/// BUG-132: Vorgabe von `%UserTemplate1` [UNBESTÄTIGT, skin-templates.md Nachtrag 2026-12-31].
pub const USER_TEMPLATE_1: &str = "%IF(%Title,%Title,%FileName)";
/// BUG-132: Vorgabe von `%UserTemplate2` [UNBESTÄTIGT, skin-templates.md Nachtrag 2026-12-31].
pub const USER_TEMPLATE_2: &str = "%Artist";
/// BUG-132: Vorgabe von `%UserTemplate3` [UNBESTÄTIGT, skin-templates.md Nachtrag 2026-12-31].
pub const USER_TEMPLATE_3: &str = "%Album";
/// BUG-131: Vorgabe von `%UserTemplate4` [UNBESTÄTIGT, aus der Anzeige der Referenz mit M5].
pub const USER_TEMPLATE_4: &str = "%IF(%Artist,%Artist,) - %Album";
/// BUG-131: Vorgabe von `%UserTemplate5` [UNBESTÄTIGT, aus der Anzeige der Referenz mit M5].
pub const USER_TEMPLATE_5: &str = "%FileFormat, %SampleRate, %BitRate, %BitDepth, %Channels";

/// Funktionsmakros (§2, §3); `time` aus §4.
const FUNCTIONS: &[&str] = &[
    "Caps",
    "Caps2",
    "Case",
    "Char",
    "Dec",
    "Detransliterate",
    "ExtractFileExt",
    "FileDir",
    "FileName",
    "FileParentDir",
    "Format",
    "IF",
    "IFEqual",
    "IFGreater",
    "IFGreaterOrEqual",
    "Inc",
    "Length",
    "Low",
    "PrefixToTail",
    "PrefixTrim",
    "Random",
    "Remove",
    "RemoveFileExt",
    "Replace",
    "ReplaceEx",
    "StrCopy",
    "StrLeft",
    "StrPos",
    "StrRight",
    "StrTrim",
    "StrTrimDiacritic",
    "Today",
    "Transliterate",
    "Up",
    "time",
];

/// Ende der Ausgabe nach einem unbekannten Makro (§3 v0.3).
struct Stop;

/// Setzt `template` mit dem Wert `value` ein (Regeln siehe Modulbeschreibung). Ein `%` ohne
/// folgenden Buchstaben oder Ziffer bleibt stehen; eine Klammer ohne Schluss wird mit dem Rest
/// wörtlich ausgegeben.
pub fn render(template: &str, value: &TextValue) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let _ = eval(&chars, value, &mut out);
    out
}

fn eval(chars: &[char], value: &TextValue, out: &mut String) -> Result<(), Stop> {
    let file = matches!(value, TextValue::FileInfo(_));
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
        let run: String = chars[i + 1..j].iter().collect();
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
                return Ok(());
            }
            let args = &chars[j + 1..k];
            match FUNCTIONS.iter().find(|f| f.eq_ignore_ascii_case(&run)) {
                Some(f) => out.push_str(&function(f, args, value)?),
                None if file => return Err(Stop),
                None => {}
            }
            i = k + 1;
            continue;
        }
        if run.eq_ignore_ascii_case("v") && !file {
            out.push_str(&value.display());
            i = j;
            continue;
        }
        // andere Werte: Makro ohne Wert → leer (Rückfrage 69)
        if let TextValue::FileInfo(t) = value {
            // der ganze Name muss bekannt sein: `%Codec` ist unbekannt, nicht `%C` + „odec“
            let Some(name) = VALUE_MACROS.iter().find(|n| n.eq_ignore_ascii_case(&run)) else {
                return Err(Stop);
            };
            out.push_str(&file_macro(name, t));
        }
        i = j;
    }
    Ok(())
}

/// Argumente an Kommas der obersten Ebene trennen.
fn split_args(args: &[char]) -> Vec<&[char]> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (k, c) in args.iter().enumerate() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&args[start..k]);
                start = k + 1;
            }
            _ => {}
        }
    }
    out.push(&args[start..]);
    out
}

fn number(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok()
}

fn fmt_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        v.to_string()
    }
}

/// Vergleich zweier Texte: numerisch, wenn beide Zahlen sind (Vorschlag §2), sonst als Text.
fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        _ => a.cmp(b),
    }
}

fn caps(s: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for c in s.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        start = c.is_whitespace();
    }
    out
}

fn function(name: &str, args: &[char], value: &TextValue) -> Result<String, Stop> {
    if name == "time" {
        let a: String = args.iter().collect();
        let mut f = a.split(';');
        let parts = f.next().unwrap_or("");
        let sep = f.next().unwrap_or(":");
        let suppress = f.next().is_some_and(|s| s.trim().eq_ignore_ascii_case("Z"));
        return Ok(match value {
            TextValue::Time { ms, .. } => format_time(*ms, parts, sep, suppress),
            TextValue::Remaining { ms } => signed(*ms, format_time(*ms, parts, sep, suppress)),
            _ => String::new(),
        });
    }
    let mut a = Vec::new();
    for part in split_args(args) {
        let mut s = String::new();
        eval(part, value, &mut s)?;
        a.push(s);
    }
    let arg = |k: usize| a.get(k).map(String::as_str).unwrap_or("");
    let int = |k: usize| number(arg(k)).map_or(0, |v| v as i64);
    let chars = |k: usize| arg(k).chars().collect::<Vec<char>>();
    let truthy = |s: &str| match number(s) {
        Some(v) => v != 0.0,
        None => !s.is_empty(),
    };
    use std::cmp::Ordering::*;
    Ok(match name {
        "IF" => {
            if truthy(arg(0)) {
                arg(1)
            } else {
                arg(2)
            }
        }
        .to_owned(),
        "IFEqual" | "IFGreater" | "IFGreaterOrEqual" => {
            let o = compare(arg(0), arg(1));
            let yes = match name {
                "IFEqual" => o == Equal,
                "IFGreater" => o == Greater,
                _ => o != Less,
            };
            if yes { arg(2) } else { arg(3) }.to_owned()
        }
        "Case" => a
            .iter()
            .find(|s| !s.is_empty())
            .cloned()
            .unwrap_or_default(),
        "Char" => u32::try_from(int(0))
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default(),
        "Caps" => caps(arg(0)),
        "Caps2" => caps(&arg(0).to_lowercase()),
        "Length" => arg(0).chars().count().to_string(),
        "Low" => arg(0).to_lowercase(),
        "Up" => arg(0).to_uppercase(),
        "Replace" if !arg(1).is_empty() => arg(0).replace(arg(1), arg(2)),
        "Replace" => arg(0).to_owned(),
        "ReplaceEx" => {
            let mut s = arg(0).to_owned();
            for pair in a[1.min(a.len())..].chunks(2) {
                if let [from, to] = pair {
                    if !from.is_empty() {
                        s = s.replace(from.as_str(), to);
                    }
                }
            }
            s
        }
        "Remove" => {
            let mut s = arg(0).to_owned();
            for r in a.iter().skip(1).filter(|r| !r.is_empty()) {
                s = s.replace(r.as_str(), "");
            }
            s
        }
        "StrLeft" => chars(0).iter().take(int(1).max(0) as usize).collect(),
        "StrRight" => {
            let c = chars(0);
            let n = (int(1).max(0) as usize).min(c.len());
            c[c.len() - n..].iter().collect()
        }
        "StrCopy" => {
            let c = chars(0);
            let p = (int(1).max(1) as usize - 1).min(c.len());
            c[p..].iter().take(int(2).max(0) as usize).collect()
        }
        "StrPos" => arg(1)
            .find(arg(0))
            .filter(|_| !arg(0).is_empty())
            .map_or(0, |b| arg(1)[..b].chars().count() + 1)
            .to_string(),
        "StrTrim" => arg(0).trim().to_owned(),
        "Inc" => fmt_number(number(arg(0)).unwrap_or(0.0) + number(arg(1)).unwrap_or(0.0)),
        "Dec" => fmt_number(number(arg(0)).unwrap_or(0.0) - number(arg(1)).unwrap_or(0.0)),
        "ExtractFileExt" => std::path::Path::new(arg(0))
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default(),
        "RemoveFileExt" => match arg(0).rfind('.') {
            Some(p) if !arg(0)[p..].contains('/') => arg(0)[..p].to_owned(),
            _ => arg(0).to_owned(),
        },
        "FileDir" | "FileName" | "FileParentDir" => match value {
            TextValue::FileInfo(t) => file_macro(name, t),
            _ => String::new(),
        },
        // ohne Umsetzung (Rückfrage 129)
        _ => String::new(),
    })
}

/// Dauer `m:ss`, ab einer Stunde `h:mm:ss` (§3 v0.3).
pub(crate) fn short_duration(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Wert eines Makros für Titeldaten (§3 v0.3).
fn file_macro(name: &str, t: &TrackData) -> String {
    let opt = |v: &Option<String>| v.clone().unwrap_or_default();
    match name.to_ascii_lowercase().as_str() {
        "a" | "album" => opt(&t.album),
        "r" | "artist" => opt(&t.artist),
        "t" | "title" => opt(&t.title),
        "y" | "year" => t
            .date
            .as_deref()
            .map(|d| {
                d.split(['-', '.', '/'])
                    .next()
                    .unwrap_or(d)
                    .trim()
                    .to_owned()
            })
            .unwrap_or_default(),
        "g" | "genre" => opt(&t.genre),
        "b" | "bitrate" => format!("{} kbps", t.bitrate_kbps().round() as u64),
        "h" | "samplerate" => format!("{} kHz", t.sample_rate / 1000),
        "c" | "channels" => match t.channels {
            1 => "Mono".into(),
            2 => "Stereo".into(),
            n => n.to_string(),
        },
        "s" | "filesize" => format!("{:.2} MB", t.file_size as f64 / 1_048_576.0),
        "l" | "duration" if t.stream => String::new(),
        "l" | "duration" => short_duration(t.duration_ms),
        "e" | "fileformat" => t.format_name(),
        "f" | "filename" => t.file_stem(),
        "d" | "filedir" => t.dir(),
        "fileparentdir" => t
            .path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        "bitdepth" => t.bit_depth.map(|b| format!("{b} bit")).unwrap_or_default(),
        "tracknumber" => t.track_number.map(|n| n.to_string()).unwrap_or_default(),
        "index" => format!("{:02}", t.index),
        // J3 (theme-jamdark.md §5.1 „Platz in der Playlist 3 / 12“): Anzahl der Einträge der
        // Playlist; ohne Angabe leer wie bisher (Rückfrage 520)
        "total" if t.total > 0 => t.total.to_string(),
        "playcount" | "rating" => "-".into(),
        "albumartist" => opt(&t.album_artist),
        "comment" => opt(&t.comment),
        "usertemplate1" => render(USER_TEMPLATE_1, &TextValue::FileInfo(Box::new(t.clone()))),
        "usertemplate2" => render(USER_TEMPLATE_2, &TextValue::FileInfo(Box::new(t.clone()))),
        "usertemplate3" => render(USER_TEMPLATE_3, &TextValue::FileInfo(Box::new(t.clone()))),
        "usertemplate4" => render(USER_TEMPLATE_4, &TextValue::FileInfo(Box::new(t.clone()))),
        "usertemplate5" => render(USER_TEMPLATE_5, &TextValue::FileInfo(Box::new(t.clone()))),
        // bekannt, ohne Wert (u. a. `%M`, Statistik, Dateizeiten)
        _ => String::new(),
    }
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
        let rem = TextValue::Remaining { ms: 90_000 };
        assert_eq!(render("[%v]", &rem), "[-00:01:30]");
        assert_eq!(render("%time(MS;:;Z)", &rem), "-1:30");
        assert_eq!(TextValue::Remaining { ms: 0 }.display(), "00:00:00");
    }

    fn morning_light() -> TextValue {
        TextValue::FileInfo(Box::new(TrackData {
            path: "/ref/own/audio/01 Morning Light.wav".into(),
            title: Some("Morning Light".into()),
            artist: Some("Jam Test Band".into()),
            album: Some("First Album".into()),
            genre: Some("Test".into()),
            date: Some("2026".into()),
            track_number: Some(1),
            duration_ms: 95_000,
            sample_rate: 44_100,
            channels: 2,
            bit_depth: Some(16),
            file_size: 16_758_158,
            index: 1,
            ..TrackData::default()
        }))
    }

    /// `skin-templates.md` §3 v0.3: Werte im Beispiel (Vorlagen `X=[%X]`).
    #[test]
    fn file_info_macros() {
        let v = morning_light();
        for (m, want) in [
            ("A", "First Album"),
            ("Album", "First Album"),
            ("R", "Jam Test Band"),
            ("Artist", "Jam Test Band"),
            ("T", "Morning Light"),
            ("Title", "Morning Light"),
            ("Y", "2026"),
            ("Year", "2026"),
            ("G", "Test"),
            ("Genre", "Test"),
            ("B", "1411 kbps"),
            ("Bitrate", "1411 kbps"),
            ("BitRate", "1411 kbps"),
            ("H", "44 kHz"),
            ("SampleRate", "44 kHz"),
            ("C", "Stereo"),
            ("Channels", "Stereo"),
            ("S", "15.98 MB"),
            ("FileSize", "15.98 MB"),
            ("L", "1:35"),
            ("Duration", "1:35"),
            ("E", "WAV"),
            ("FileFormat", "WAV"),
            ("F", "01 Morning Light"),
            ("FileName", "01 Morning Light"),
            ("D", "/ref/own/audio"),
            ("FileDir", "/ref/own/audio"),
            ("BitDepth", "16 bit"),
            ("TrackNumber", "1"),
            ("Index", "01"),
            ("PlayCount", "-"),
            ("Rating", "-"),
            ("M", ""),
            ("AlbumArtist", ""),
            ("Comment", ""),
            ("Total", ""),
        ] {
            assert_eq!(
                render(&format!("{m}=[%{m}]"), &v),
                format!("{m}=[{want}]"),
                "{m}"
            );
        }
        // unbekannt: Ausgabe endet
        for m in [
            "I", "J", "K", "N", "O", "P", "Q", "U", "V", "W", "X", "Z", "Codec", "FileExt",
            "FilePath", "v",
        ] {
            assert_eq!(
                render(&format!("{m}=[%{m}] Rest"), &v),
                format!("{m}=["),
                "{m}"
            );
        }
        // J3 (Rückfrage 520): `%Total` = Anzahl der Einträge der Playlist, sonst leer
        let TextValue::FileInfo(mut t) = v.clone() else {
            unreachable!()
        };
        t.index = 3;
        t.total = 12;
        let w = TextValue::FileInfo(t);
        assert_eq!(render("%Inc(%Index,0) / %Total", &w), "3 / 12");
        assert_eq!(render("[%IF(%Total,%Total,-)]", &v), "[-]");
        // Funktionen mit Titeldaten
        assert_eq!(
            render("%IF(%Artist,%Artist,?) - %Title", &v),
            "Jam Test Band - Morning Light"
        );
        assert_eq!(render("%IF(%Comment,x,leer)", &v), "leer");
        assert_eq!(
            render("%Replace(%Up(%IF(%A,«%A»,)),;,%Char(46) )", &v),
            "«FIRST ALBUM»"
        );
        assert_eq!(render("x%Ti", &v), "x");
        assert_eq!(render("%Foo(1)x", &v), "");
    }

    #[test]
    fn functions() {
        let v = TextValue::Text(String::new());
        assert_eq!(render("%Caps(hello world)", &v), "Hello World");
        assert_eq!(render("%Case(,,b,c)", &v), "b");
        assert_eq!(render("%IFGreater(10,9,ja,nein)", &v), "ja");
        assert_eq!(render("%IFEqual(a,b,ja,nein)", &v), "nein");
        assert_eq!(render("%StrCopy(abcdef,2,3)", &v), "bcd");
        assert_eq!(render("%StrPos(c,abc)", &v), "3");
        assert_eq!(render("%StrRight(abc,2)", &v), "bc");
        assert_eq!(render("%Length(abc)", &v), "3");
        assert_eq!(render("%Inc(4,2)/%Dec(4,2)", &v), "6/2");
        assert_eq!(
            render("%RemoveFileExt(a.b.wav)%ExtractFileExt(x.wav)", &v),
            "a.b.wav"
        );
    }
}
