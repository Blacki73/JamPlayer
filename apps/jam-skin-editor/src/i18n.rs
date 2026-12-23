//! Texte des Editors deutsch/englisch über eigene Sprachdateien (`lang/de.lang`, `lang/en.lang`,
//! eingebettet), Format wie im Player: je Zeile `schlüssel = Text`, `#` Kommentar, `{name}`
//! Platzhalter. Fehlt ein Schlüssel, gilt der deutsche Text, sonst der Schlüssel. Sprache aus
//! `LC_ALL`, `LC_MESSAGES`, `LANG` (beginnt mit `en` → Englisch, sonst Deutsch).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const DE: &str = include_str!("../lang/de.lang");
const EN: &str = include_str!("../lang/en.lang");

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Englisch wählen (sonst Deutsch).
pub fn set_english(en: bool) {
    ENGLISH.store(en, Ordering::Relaxed);
}

/// Englisch gewählt?
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Sprache aus den Umgebungswerten: erster nicht leerer Wert beginnt mit `en`.
pub fn english_from_env_values(values: &[Option<String>]) -> bool {
    values
        .iter()
        .flatten()
        .find(|v| !v.trim().is_empty())
        .is_some_and(|v| v.trim().to_ascii_lowercase().starts_with("en"))
}

/// Sprache aus der Umgebung des Prozesses.
pub fn english_from_env() -> bool {
    let get = |k: &str| std::env::var(k).ok();
    english_from_env_values(&[get("LC_ALL"), get("LC_MESSAGES"), get("LANG")])
}

/// Sprachdatei lesen (Fehler: Zeile ohne `=`, doppelter Schlüssel).
pub fn parse(src: &'static str) -> Result<HashMap<&'static str, String>, String> {
    let mut map = HashMap::new();
    for (n, line) in src.lines().enumerate() {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("Zeile {}: kein „=“", n + 1));
        };
        let k = k.trim();
        if map.insert(k, v.trim().replace("\\n", "\n")).is_some() {
            return Err(format!("Zeile {}: „{k}“ doppelt", n + 1));
        }
    }
    Ok(map)
}

fn table(en: bool) -> &'static HashMap<&'static str, String> {
    static T: [OnceLock<HashMap<&'static str, String>>; 2] = [OnceLock::new(), OnceLock::new()];
    T[usize::from(en)].get_or_init(|| parse(if en { EN } else { DE }).unwrap_or_default())
}

/// Text zum Schlüssel.
pub fn tr(key: &str) -> &str {
    let get = |en| table(en).get(key).map(String::as_str);
    get(english()).or_else(|| get(false)).unwrap_or(key)
}

/// Text mit Platzhaltern `{name}`.
pub fn trf(key: &str, args: &[(&str, &str)]) -> String {
    let mut s = tr(key).to_owned();
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beide Sprachdateien lesbar, gleiche Schlüssel.
    #[test]
    fn lang_files_match() {
        let de = parse(DE).unwrap();
        let en = parse(EN).unwrap();
        let mut a: Vec<_> = de.keys().collect();
        let mut b: Vec<_> = en.keys().collect();
        a.sort();
        b.sort();
        assert_eq!(a, b);
        assert!(english_from_env_values(&[None, Some("en_GB.UTF-8".into())]));
        assert!(!english_from_env_values(&[
            Some("C.UTF-8".into()),
            Some("en".into())
        ]));
    }
}
