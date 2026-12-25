//! BUG-088: Faktor der Oberfläche wie im Player: `--scale auto|PROZENT`, sonst `ui_scale` aus
//! den Einstellungen des Players (`$XDG_CONFIG_HOME/jamplayer/settings.json`, sonst
//! `~/.config/jamplayer/settings.json`), sonst automatisch (Faktor des Systems).

use std::path::{Path, PathBuf};

/// Wert von `--scale`: `auto` → `Some(None)`, Prozent 100 … 300 (auf 5-%-Schritte gerundet)
/// → `Some(Some(p))`; sonst `None` (ungültig).
pub fn parse(v: &str) -> Option<Option<u16>> {
    let v = v.trim().trim_end_matches('%').trim();
    if v.eq_ignore_ascii_case("auto") {
        return Some(None);
    }
    match v.parse::<u16>() {
        Ok(p) if (100..=300).contains(&p) => Some(Some(round5(p))),
        _ => None,
    }
}

fn round5(p: u16) -> u16 {
    ((u32::from(p) + 2) / 5 * 5).clamp(100, 300) as u16
}

/// Gewählter Faktor: Aufruf vor Einstellung (0 = automatisch); `None` = automatisch.
pub fn choice(cli: Option<Option<u16>>, setting: u16) -> Option<u16> {
    cli.unwrap_or((setting != 0).then(|| round5(setting)))
}

/// Ort der Einstellungen des Players.
pub fn settings_file() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    env("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("jamplayer").join("settings.json"))
}

/// `ui_scale` aus der Einstellungsdatei (0 = automatisch, auch ohne Datei oder Angabe).
pub fn settings_ui_scale(path: Option<&Path>) -> u16 {
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .map_or(0, |t| ui_scale_of(&t))
}

/// `"ui_scale": N` aus dem JSON der Einstellungen (flache Suche; die Datei schreibt der
/// Player). Ohne Angabe 0.
pub fn ui_scale_of(json: &str) -> u16 {
    let Some(k) = json.find("\"ui_scale\"") else {
        return 0;
    };
    let rest = json[k + "\"ui_scale\"".len()..].trim_start();
    let Some(rest) = rest.strip_prefix(':') else {
        return 0;
    };
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-088: `--scale` geht vor, sonst `ui_scale` des Players, sonst automatisch.
    #[test]
    fn scale_from_cli_or_player_settings() {
        assert_eq!(parse("130"), Some(Some(130)));
        assert_eq!(parse("132%"), Some(Some(130)));
        assert_eq!(parse("auto"), Some(None));
        assert_eq!(parse("90"), None);
        assert_eq!(parse("x"), None);
        let json = "{\n  \"volume_step\": 2,\n  \"ui_scale\": 130\n}";
        assert_eq!(ui_scale_of(json), 130);
        assert_eq!(ui_scale_of("{}"), 0);
        assert_eq!(choice(None, ui_scale_of(json)), Some(130));
        assert_eq!(choice(Some(Some(150)), 130), Some(150));
        assert_eq!(choice(Some(None), 130), None, "auto geht vor");
        assert_eq!(choice(None, 0), None);
        let dir = std::env::temp_dir().join(format!("jam-ed-scale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("settings.json");
        std::fs::write(&f, json).unwrap();
        assert_eq!(settings_ui_scale(Some(&f)), 130);
        assert_eq!(settings_ui_scale(Some(&dir.join("fehlt.json"))), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
