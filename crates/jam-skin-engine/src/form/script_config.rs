//! Skin-Konfiguration für `ConfigGet`/`ConfigSet` (`skin-script-runtime.md` §4.1, offene
//! Punkte Nr. 5): eine Datei je Skin unter `$XDG_CONFIG_HOME/jamplayer/skins/<Skin>.ini`.
//!
//! Format (JamPlayer, frei): Abschnitt `[Config]`, je Zeile `Schlüssel=Typ:Wert` mit Typ `b`
//! (0/1), `i` (Ganzzahl), `f` (Gleitkomma) oder `s` (Text). In Schlüssel und Wert sind `\`,
//! `=`, Zeilenumbrüche und Steuerzeichen als `\xHH` geschrieben. Zeilen mit `;` oder `#` am
//! Anfang sind Kommentare.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::script::Value;

/// Gespeicherter Wert.
#[derive(Debug, Clone, PartialEq)]
enum ConfigValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl ConfigValue {
    fn of(v: &Value) -> ConfigValue {
        match v {
            Value::Bool(b) => ConfigValue::Bool(*b),
            Value::Int(i) => ConfigValue::Int(*i),
            Value::Float(f) => ConfigValue::Float(*f),
            other => ConfigValue::Text(other.to_text()),
        }
    }

    fn value(&self) -> Value {
        match self {
            ConfigValue::Bool(b) => Value::Bool(*b),
            ConfigValue::Int(i) => Value::Int(*i),
            ConfigValue::Float(f) => Value::Float(*f),
            ConfigValue::Text(t) => Value::Str(t.clone()),
        }
    }

    fn encode(&self) -> String {
        match self {
            ConfigValue::Bool(b) => format!("b:{}", u8::from(*b)),
            ConfigValue::Int(i) => format!("i:{i}"),
            // `{:?}` gibt f64 verlustfrei aus
            ConfigValue::Float(f) => format!("f:{f:?}"),
            ConfigValue::Text(t) => format!("s:{}", escape(t)),
        }
    }

    fn decode(s: &str) -> Option<ConfigValue> {
        let (ty, v) = s.split_once(':')?;
        Some(match ty {
            "b" => ConfigValue::Bool(v.trim() == "1"),
            "i" => ConfigValue::Int(v.trim().parse().ok()?),
            "f" => ConfigValue::Float(v.trim().parse().ok()?),
            "s" => ConfigValue::Text(unescape(v)?),
            _ => return None,
        })
    }
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c == '\\' || c == '=' || c == '[' || c.is_control() {
            for b in c.to_string().bytes() {
                out.push_str(&format!("\\x{b:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn unescape(s: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            let hex = s.get(i + 2..i + 4)?;
            if b.get(i + 1) != Some(&b'x') {
                return None;
            }
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            i += 4;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(bytes).ok()
}

/// Pfad der Konfigurationsdatei eines Skins: `$XDG_CONFIG_HOME/jamplayer/skins/<Skin>.ini`,
/// ohne `XDG_CONFIG_HOME` (oder leer) `$HOME/.config/…`. Zeichen, die in Dateinamen stören
/// (`/`, `\`, Steuerzeichen), werden durch `_` ersetzt. `None` ohne Skinnamen oder ohne
/// beide Variablen.
pub fn skin_config_path(
    skin_name: &str,
    xdg_config_home: Option<&OsStr>,
    home: Option<&OsStr>,
) -> Option<PathBuf> {
    let name: String = skin_name
        .trim()
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    let base = match xdg_config_home.filter(|x| !x.is_empty()) {
        Some(x) => PathBuf::from(x),
        None => Path::new(home.filter(|h| !h.is_empty())?).join(".config"),
    };
    Some(
        base.join("jamplayer")
            .join("skins")
            .join(format!("{name}.ini")),
    )
}

/// Werte von `ConfigGet`/`ConfigSet`; mit Pfad dauerhaft in einer Datei, sonst nur im
/// Speicher.
#[derive(Debug, Clone, Default)]
pub(super) struct ConfigStore {
    path: Option<PathBuf>,
    values: BTreeMap<String, ConfigValue>,
    loaded: bool,
}

impl ConfigStore {
    /// Speicher mit Datei `path` (gelesen beim ersten Zugriff).
    pub(super) fn with_path(path: Option<PathBuf>) -> ConfigStore {
        ConfigStore {
            path,
            ..ConfigStore::default()
        }
    }

    /// Pfad der Datei.
    pub(super) fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Liest die Datei, falls noch nicht geschehen. Meldungen (unlesbare Zeilen, Fehler) in
    /// `log`; eine fehlende Datei ist kein Fehler.
    fn load(&mut self, log: &mut Vec<String>) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let Some(path) = &self.path else {
            return;
        };
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                log.push(format!("Konfiguration {}: {e}", path.display()));
                return;
            }
        };
        for (k, line) in text.lines().enumerate() {
            let l = line.trim_end_matches('\r');
            if l.trim().is_empty() || l.starts_with([';', '#', '[']) {
                continue;
            }
            let parsed = l
                .split_once('=')
                .and_then(|(key, v)| Some((unescape(key)?, ConfigValue::decode(v)?)));
            match parsed {
                Some((key, v)) => {
                    self.values.insert(key, v);
                }
                None => log.push(format!(
                    "Konfiguration {}, Zeile {}: unlesbar, ignoriert",
                    path.display(),
                    k + 1
                )),
            }
        }
    }

    /// `ConfigGet`.
    pub(super) fn get(&mut self, key: &str, log: &mut Vec<String>) -> Option<Value> {
        self.load(log);
        self.values.get(key).map(ConfigValue::value)
    }

    /// `ConfigSet`: Wert merken und die Datei neu schreiben.
    pub(super) fn set(&mut self, key: &str, value: &Value, log: &mut Vec<String>) {
        self.load(log);
        self.values.insert(key.to_owned(), ConfigValue::of(value));
        let Some(path) = &self.path else {
            return;
        };
        let mut text =
            String::from("; JAM|Player – Skin-Konfiguration (ConfigGet/ConfigSet)\n[Config]\n");
        for (k, v) in &self.values {
            text.push_str(&format!("{}={}\n", escape(k), v.encode()));
        }
        let r = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, text));
        if let Err(e) = r {
            log.push(format!(
                "Konfiguration {} nicht geschrieben: {e}",
                path.display()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_roundtrip() {
        for s in ["", "a=b", "x\\y", "Zeile\nzwei", "[Abschnitt]", "äöü €"] {
            assert_eq!(unescape(&escape(s)).as_deref(), Some(s));
            assert!(!escape(s).contains(['=', '\n']));
        }
        for v in [
            ConfigValue::Bool(true),
            ConfigValue::Int(-5),
            ConfigValue::Float(0.1),
            ConfigValue::Text("a=b;c".into()),
        ] {
            assert_eq!(ConfigValue::decode(&v.encode()), Some(v));
        }
    }

    #[test]
    fn config_path() {
        let p = skin_config_path("My/Skin", Some(OsStr::new("/x")), Some(OsStr::new("/h")));
        assert_eq!(p, Some(PathBuf::from("/x/jamplayer/skins/My_Skin.ini")));
        let p = skin_config_path("S", Some(OsStr::new("")), Some(OsStr::new("/h")));
        assert_eq!(p, Some(PathBuf::from("/h/.config/jamplayer/skins/S.ini")));
        assert_eq!(skin_config_path("", None, Some(OsStr::new("/h"))), None);
        assert_eq!(skin_config_path("S", None, None), None);
    }
}
