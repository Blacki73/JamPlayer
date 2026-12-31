//! Mehrsprachigkeit der Oberfläche (V5, JamPlayer-Festlegung, Rückfrage 214).
//!
//! Eigene Sprachdateien `lang/de.lang` und `lang/en.lang` (im Programm eingebettet), je Zeile
//! `schlüssel = Text`; `#` am Zeilenanfang ist ein Kommentar, `\n` im Text ein Zeilenumbruch,
//! `{name}` ein Platzhalter für [`trf`]. Fehlt ein Schlüssel in der gewählten Sprache, gilt der
//! deutsche Text, fehlt er auch dort, der Schlüssel selbst.
//!
//! Vorgabe aus der Umgebung (`LC_ALL`, `LC_MESSAGES`, `LANG`, in dieser Reihenfolge, der erste
//! nicht leere Wert): beginnt er mit `en`, Englisch, sonst Deutsch. Gewählt wird im Dialog
//! „Einstellungen“ (gespeichert in `settings.json`).

use std::collections::HashMap;
use std::sync::OnceLock;

/// Sprache der Oberfläche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    De,
    En,
}

impl Lang {
    /// Alle Sprachen in Anzeigereihenfolge.
    pub const ALL: [Lang; 2] = [Lang::De, Lang::En];

    /// Kürzel in der Einstellungsdatei.
    pub fn code(self) -> &'static str {
        match self {
            Lang::De => "de",
            Lang::En => "en",
        }
    }

    /// Aus dem Kürzel (`de`, `en`, auch `en_US.UTF-8`); sonst `None`.
    pub fn from_code(s: &str) -> Option<Lang> {
        let s = s.trim().to_ascii_lowercase();
        if s.starts_with("en") {
            Some(Lang::En)
        } else if s.starts_with("de") {
            Some(Lang::De)
        } else {
            None
        }
    }

    /// Name der Sprache in ihr selbst.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::De => "Deutsch",
            Lang::En => "English",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Lang::De => DE,
            Lang::En => EN,
        }
    }
}

const DE: &str = include_str!("../lang/de.lang");
const EN: &str = include_str!("../lang/en.lang");

const HELP_DE: &str = include_str!("../lang/help.de.txt");
const HELP_EN: &str = include_str!("../lang/help.en.txt");

// Im Programm gilt die Wahl für alle Threads; in den Tests je Thread (Tests laufen parallel).
#[cfg(not(test))]
static CURRENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

fn load_current() -> u8 {
    #[cfg(not(test))]
    return CURRENT.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    return CURRENT.with(std::cell::Cell::get);
}

fn store_current(v: u8) {
    #[cfg(not(test))]
    CURRENT.store(v, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.with(|c| c.set(v));
}

/// Gewählte Sprache.
pub fn lang() -> Lang {
    match load_current() {
        1 => Lang::En,
        _ => Lang::De,
    }
}

/// Sprache wählen (gilt für alle folgenden Texte).
pub fn set_lang(l: Lang) {
    store_current(match l {
        Lang::De => 0,
        Lang::En => 1,
    });
    // Texte, die die Skin-Engine selbst zeichnet (Rückfrage 524); in den Tests bleibt die
    // englische Vorgabe der Engine (Tests laufen parallel, die Engine-Texte gelten global)
    #[cfg(not(test))]
    jam_skin_engine::uitext::set_ui_texts(Some(engine_texts(l)));
}

/// Spaltenköpfe der Bibliothekstabelle und Suchhinweis des Skins in der Sprache `l`.
pub fn engine_texts(l: Lang) -> jam_skin_engine::uitext::UiTexts {
    const KEYS: [&str; jam_skin_engine::ML_COLUMNS.len()] = [
        "ml.col.num",
        "ml.col.file_name",
        "ml.col.title",
        "ml.col.album",
        "ml.col.artist",
        "ml.col.genre",
        "ml.col.year",
        "ml.col.labels",
        "ml.col.duration",
        "ml.col.rating",
        "ml.col.user_rating",
        "ml.col.last_played",
    ];
    jam_skin_engine::uitext::UiTexts {
        columns: KEYS.map(|k| tr_in(l, k).to_owned()),
        search_hint: tr_in(l, "skin.search_hint").to_owned(),
        no_results: tr_in(l, "skin.no_results").to_owned(),
    }
}

/// Hilfetext von `jamplayer --help` (eigene Datei je Sprache, `lang/help.*.txt`).
pub fn help() -> &'static str {
    match lang() {
        Lang::De => HELP_DE,
        Lang::En => HELP_EN,
    }
}

/// Sprache aus den Umgebungswerten (`LC_ALL`, `LC_MESSAGES`, `LANG`).
pub fn lang_from_env_values(values: &[Option<String>]) -> Lang {
    values
        .iter()
        .flatten()
        .find(|v| !v.trim().is_empty())
        .and_then(|v| Lang::from_code(v))
        .unwrap_or_default()
}

/// Sprache aus der Umgebung des Prozesses.
pub fn lang_from_env() -> Lang {
    let get = |k: &str| std::env::var(k).ok();
    lang_from_env_values(&[get("LC_ALL"), get("LC_MESSAGES"), get("LANG")])
}

/// Sprache aus der Einstellung (`de`/`en`), sonst aus der Umgebung.
pub fn resolve(setting: Option<&str>) -> Lang {
    setting
        .and_then(Lang::from_code)
        .unwrap_or_else(lang_from_env)
}

/// Liest eine Sprachdatei: Schlüssel → Text (Fehler: Zeilennummern ohne `=`, doppelte
/// Schlüssel).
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
        let v = v.trim().replace("\\n", "\n");
        if map.insert(k, v).is_some() {
            return Err(format!("Zeile {}: „{k}“ doppelt", n + 1));
        }
    }
    Ok(map)
}

fn table(l: Lang) -> &'static HashMap<&'static str, String> {
    static TABLES: [OnceLock<HashMap<&'static str, String>>; 2] =
        [OnceLock::new(), OnceLock::new()];
    let k = match l {
        Lang::De => 0,
        Lang::En => 1,
    };
    TABLES[k].get_or_init(|| parse(l.source()).unwrap_or_default())
}

/// Text zu `key` in der Sprache `l` (Rückfall Deutsch, dann der Schlüssel).
pub fn tr_in(l: Lang, key: &'static str) -> &'static str {
    table(l)
        .get(key)
        .or_else(|| table(Lang::De).get(key))
        .map_or(key, String::as_str)
}

/// Text zu `key` in der gewählten Sprache.
pub fn tr(key: &'static str) -> &'static str {
    tr_in(lang(), key)
}

/// Text mit Platzhaltern `{name}`.
pub fn trf(key: &'static str, args: &[(&str, &str)]) -> String {
    let mut s = tr(key).to_owned();
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beide Dateien lesbar, gleiche Schlüssel, gleiche Platzhalter, nichts leer.
    #[test]
    fn every_key_in_both_languages() {
        let de = parse(DE).expect("de.lang");
        let en = parse(EN).expect("en.lang");
        let mut missing_en: Vec<_> = de.keys().filter(|k| !en.contains_key(*k)).collect();
        let mut missing_de: Vec<_> = en.keys().filter(|k| !de.contains_key(*k)).collect();
        missing_en.sort();
        missing_de.sort();
        assert!(missing_en.is_empty(), "fehlt in en: {missing_en:?}");
        assert!(missing_de.is_empty(), "fehlt in de: {missing_de:?}");
        let holes = |s: &str| {
            let mut v: Vec<String> = s
                .split('{')
                .skip(1)
                .filter_map(|p| p.split_once('}').map(|(n, _)| n.to_owned()))
                .collect();
            v.sort();
            v
        };
        for (k, v) in &de {
            assert!(!v.is_empty(), "{k} leer (de)");
            assert!(!en[k].is_empty(), "{k} leer (en)");
            assert_eq!(holes(v), holes(&en[k]), "Platzhalter von {k}");
        }
        assert!(de.len() > 100, "nur {} Schlüssel", de.len());
        // V7 (Antwort 216): Zeilenmodus und Meldungen zu Kommandozeilenoptionen übersetzt
        for prefix in ["cli.", "line."] {
            let n = de.keys().filter(|k| k.starts_with(prefix)).count();
            assert!(n >= 10, "nur {n} Schlüssel {prefix}*");
        }
        for k in de
            .keys()
            .filter(|k| k.starts_with("cli.") || k.starts_with("line."))
        {
            let same = de[k] == en[k];
            // Zeichen und Befehle wie „j NUMMER“ dürfen gleich klingen, Wörter nicht
            assert!(
                !same || de[k].chars().all(|c| !c.is_alphabetic()),
                "{k} nicht übersetzt"
            );
        }
        // Hilfe: beide Sprachen, gleiche Optionen
        let opts = |s: &str| {
            let mut v: Vec<String> = s
                .split_whitespace()
                .filter(|w| w.starts_with("--") && w.len() > 2)
                .map(|w| {
                    w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                        .to_owned()
                })
                .collect();
            v.sort();
            v.dedup();
            v
        };
        assert_eq!(opts(HELP_DE), opts(HELP_EN));
    }

    /// Jeder im Quelltext benutzte Schlüssel steht in der deutschen Datei.
    /// Rückfrage 524: Spaltenköpfe der Bibliothek und Suchhinweis des Skins übersetzt; Englisch
    /// gleich den Vorgaben der Engine.
    #[test]
    fn engine_texts_per_language() {
        let de = engine_texts(Lang::De);
        assert_eq!(de.columns[1], "Dateiname");
        assert_eq!(de.columns[11], "Zuletzt gespielt");
        assert_eq!(de.search_hint, "Schnellsuche");
        assert_eq!(
            engine_texts(Lang::En),
            jam_skin_engine::uitext::UiTexts::default()
        );
    }

    #[test]
    fn used_keys_exist() {
        let de = parse(DE).unwrap();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut missing = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap_or_default();
            for pat in ["tr(\"", "trf(\"", "tr_in(l, \""] {
                let mut rest = text.as_str();
                while let Some(k) = rest.find(pat) {
                    // nur freistehende Aufrufe (nicht `attr("…")`)
                    let before = rest[..k].chars().next_back();
                    let part = &rest[k + pat.len()..];
                    rest = part;
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let key = part.split('"').next().unwrap_or("");
                    if !key.is_empty() && !key.contains(' ') && !de.contains_key(key) {
                        missing.push(format!("{}: {key}", e.path().display()));
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "Schlüssel fehlen: {missing:?}");
    }

    #[test]
    fn language_from_environment_and_fallback() {
        let v = |s: &[Option<&str>]| s.iter().map(|x| x.map(str::to_owned)).collect::<Vec<_>>();
        assert_eq!(
            lang_from_env_values(&v(&[None, None, Some("en_GB.UTF-8")])),
            Lang::En
        );
        assert_eq!(
            lang_from_env_values(&v(&[Some(""), None, Some("de_DE.UTF-8")])),
            Lang::De
        );
        assert_eq!(
            lang_from_env_values(&v(&[Some("en_US"), None, Some("de_DE")])),
            Lang::En
        );
        assert_eq!(
            lang_from_env_values(&v(&[None, None, Some("C.UTF-8")])),
            Lang::De
        );
        assert_eq!(
            lang_from_env_values(&v(&[None, None, Some("fr_FR")])),
            Lang::De
        );
        assert_eq!(lang_from_env_values(&v(&[None, None, None])), Lang::De);
        assert_eq!(resolve(Some("en")), Lang::En);
        // fehlender Schlüssel: Schlüssel selbst
        assert_eq!(tr_in(Lang::En, "gibt.es.nicht"), "gibt.es.nicht");
        assert_eq!(tr_in(Lang::En, "menu.quit"), "Quit");
        assert_eq!(tr_in(Lang::De, "menu.quit"), "Beenden");
    }
}
