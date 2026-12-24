//! Lokale Tastenkürzel des Hauptfensters (V5, JamPlayer-Festlegung, Rückfrage 215).
//!
//! Jede Aktion hat eine Vorgabe (wie bisher, Rückfrage 167) und lässt sich im Dialog
//! „Einstellungen“ neu belegen oder leeren. Gespeichert werden nur Abweichungen
//! (`settings.json`, `shortcuts`: Aktion → Taste in der Schreibweise von [`Combo::to_text`]).
//! Die Bedientasten der Playlist (↑/↓, Bild↑/↓, Pos1/Ende, Eingabe, Entf, Strg+A) und
//! Escape, Tab, Rücktaste sind fest; eine Taste, die schon eine andere Aktion hat oder fest
//! ist, wird abgelehnt (Konflikt).

use std::collections::BTreeMap;

use jam_render::window::{Key, KeyModifiers};

use crate::i18n::tr;

/// Taste mit Umschalttasten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Name einer Taste in der Datei.
fn key_name(k: Key) -> String {
    match k {
        Key::Up => "Up".into(),
        Key::Down => "Down".into(),
        Key::PageUp => "PageUp".into(),
        Key::PageDown => "PageDown".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::Enter => "Enter".into(),
        Key::Delete => "Delete".into(),
        Key::Left => "Left".into(),
        Key::Right => "Right".into(),
        Key::Space => "Space".into(),
        Key::Insert => "Insert".into(),
        Key::F2 => "F2".into(),
        Key::F4 => "F4".into(),
        Key::Backspace => "Backspace".into(),
        Key::Tab => "Tab".into(),
        Key::Escape => "Escape".into(),
        Key::Char(c) => c.to_string(),
    }
}

const NAMED: [Key; 17] = [
    Key::Up,
    Key::Down,
    Key::PageUp,
    Key::PageDown,
    Key::Home,
    Key::End,
    Key::Enter,
    Key::Delete,
    Key::Left,
    Key::Right,
    Key::Space,
    Key::Insert,
    Key::F2,
    Key::F4,
    Key::Backspace,
    Key::Tab,
    Key::Escape,
];

impl Combo {
    /// Taste ohne Umschalttasten.
    pub const fn plain(key: Key) -> Combo {
        Combo {
            key,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    /// Aus einer gedrückten Taste.
    pub fn from_key(key: Key, m: KeyModifiers) -> Combo {
        Combo {
            key,
            ctrl: m.ctrl,
            alt: m.alt,
            // Zeichen tragen die Umschalttaste schon in sich (`+`); bei Buchstaben zählt sie
            // (Y3b: Strg+Umschalt+R neben Strg+R)
            shift: m.shift && !matches!(key, Key::Char(c) if !c.is_ascii_alphabetic()),
        }
    }

    /// Passt die gedrückte Taste? Bei Zeichen außer Buchstaben zählt Umschalt nicht.
    pub fn matches(self, key: Key, m: KeyModifiers) -> bool {
        self == Combo::from_key(key, m)
    }

    /// Schreibweise in der Datei, z. B. `Ctrl+Insert`, `Alt+o`, `+`.
    pub fn to_text(self) -> String {
        let mut s = String::new();
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if on {
                s.push_str(name);
            }
        }
        s.push_str(&key_name(self.key));
        s
    }

    /// Liest [`Combo::to_text`] (Groß-/Kleinschreibung der Umschalttasten egal).
    pub fn parse(text: &str) -> Option<Combo> {
        let mut c = Combo::plain(Key::Space);
        let mut rest = text.trim();
        loop {
            let lower = rest.to_ascii_lowercase();
            if rest.len() > 1 && lower.starts_with("ctrl+") {
                c.ctrl = true;
                rest = &rest[5..];
            } else if rest.len() > 1 && lower.starts_with("alt+") {
                c.alt = true;
                rest = &rest[4..];
            } else if rest.len() > 1 && lower.starts_with("shift+") {
                c.shift = true;
                rest = &rest[6..];
            } else {
                break;
            }
        }
        c.key = NAMED
            .iter()
            .copied()
            .find(|&k| key_name(k).eq_ignore_ascii_case(rest))
            .or_else(|| {
                let mut ch = rest.chars();
                match (ch.next(), ch.next()) {
                    (Some(x), None) => Some(Key::Char(x.to_ascii_lowercase())),
                    _ => None,
                }
            })?;
        if matches!(c.key, Key::Char(x) if !x.is_ascii_alphabetic()) {
            c.shift = false;
        }
        Some(c)
    }

    /// Anzeige in der Sprache der Oberfläche, z. B. „Strg+Einfg“ bzw. „Ctrl+Ins“.
    pub fn label(self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str(tr("key.ctrl"));
            s.push('+');
        }
        if self.alt {
            s.push_str(tr("key.alt"));
            s.push('+');
        }
        if self.shift {
            s.push_str(tr("key.shift"));
            s.push('+');
        }
        let name = match self.key {
            Key::Up => tr("key.up").to_owned(),
            Key::Down => tr("key.down").to_owned(),
            Key::PageUp => tr("key.pageup").to_owned(),
            Key::PageDown => tr("key.pagedown").to_owned(),
            Key::Home => tr("key.home").to_owned(),
            Key::End => tr("key.end").to_owned(),
            Key::Enter => tr("key.enter").to_owned(),
            Key::Delete => tr("key.delete").to_owned(),
            Key::Left => tr("key.left").to_owned(),
            Key::Right => tr("key.right").to_owned(),
            Key::Space => tr("key.space").to_owned(),
            Key::Insert => tr("key.insert").to_owned(),
            Key::F2 => "F2".to_owned(),
            Key::F4 => "F4".to_owned(),
            Key::Backspace => tr("key.backspace").to_owned(),
            Key::Tab => tr("key.tab").to_owned(),
            Key::Escape => tr("key.escape").to_owned(),
            Key::Char(c) => c.to_uppercase().to_string(),
        };
        s.push_str(&name);
        s
    }
}

/// Belegbare Aktionen: Kennung, Vorgabe, Schlüssel der Beschriftung.
pub const ACTIONS: [(&str, &str, &str); 25] = [
    ("play_pause", "Space", "keys.play_pause"),
    ("next", "Ctrl+Right", "keys.next"),
    ("previous", "Ctrl+Left", "keys.previous"),
    ("seek_forward", "Right", "keys.seek_forward"),
    ("seek_backward", "Left", "keys.seek_backward"),
    ("volume_up", "+", "keys.volume_up"),
    ("volume_down", "-", "keys.volume_down"),
    ("add_files", "Insert", "keys.add_files"),
    ("add_folder", "Ctrl+Insert", "keys.add_folder"),
    ("locate", "Alt+o", "keys.locate"),
    ("info", "F4", "keys.info"),
    ("quick_search", "Ctrl+f", "keys.quick_search"),
    ("settings", "Ctrl+p", "keys.settings"),
    // W2: Musikbibliothek (wie das Hauptmenü des Vorbilds, `ui-menus.md` §5)
    ("library", "Ctrl+m", "keys.library"),
    // X2: Playlists verwalten (JamPlayer-Vorschlag, Rückfrage 238)
    ("playlist_new", "Ctrl+n", "keys.playlist_new"),
    ("playlist_rename", "F2", "keys.playlist_rename"),
    ("playlist_delete", "Ctrl+w", "keys.playlist_delete"),
    // Y1: „Adresse öffnen …“ (Internetradio)
    ("open_url", "Ctrl+u", "keys.open_url"),
    // Y3: Stream-Aufnahme starten/beenden (JamPlayer-Vorschlag, Rückfrage 288)
    ("record", "Ctrl+r", "keys.record"),
    // Y3b: Radio-Browser (Vorschlag des Auftrags, Rückfrage 300)
    ("radio_browser", "Ctrl+Shift+r", "keys.radio_browser"),
    // Y5: Podcasts (JamPlayer-Vorschlag, Rückfrage 313)
    ("podcasts", "Ctrl+Shift+p", "keys.podcasts"),
    // Y6: „Podcast abonnieren …“ (JamPlayer-Vorschlag, Rückfrage 321; A wie „abonnieren“)
    (
        "podcast_subscribe",
        "Ctrl+Shift+a",
        "keys.podcast_subscribe",
    ),
    // H4: Playlist Rückgängig/Wiederholen (Antwort 422; Kürzel wie im Menü `pmMisc`)
    ("undo", "Ctrl+z", "keys.undo"),
    ("redo", "Ctrl+Shift+z", "keys.redo"),
    // H5d (Antwort zu 470): Einträge deaktivieren/aktivieren; die Leertaste spielt schon ab
    // bzw. pausiert, daher Strg+Leertaste [UNBESTÄTIGT, Rückfrage 478]
    ("toggle_disabled", "Ctrl+Space", "keys.toggle_disabled"),
];

/// Feste Tasten (Playlist, Dialoge), nicht belegbar.
pub const RESERVED: [&str; 12] = [
    "Up",
    "Down",
    "PageUp",
    "PageDown",
    "Home",
    "End",
    "Enter",
    "Delete",
    "Ctrl+a",
    "Escape",
    "Tab",
    "Backspace",
];

/// Konflikt beim Belegen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conflict {
    /// Die Taste hat schon die Aktion (Kennung).
    Action(&'static str),
    /// Die Taste ist fest vergeben.
    Reserved,
}

/// Aktuelle Belegung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bindings {
    map: Vec<(&'static str, Option<Combo>)>,
}

impl Default for Bindings {
    fn default() -> Self {
        Self::from_overrides(&BTreeMap::new())
    }
}

impl Bindings {
    /// Vorgaben, darüber die gespeicherten Abweichungen (leer = keine Taste); unlesbare oder
    /// widersprüchliche Einträge bleiben bei der Vorgabe.
    pub fn from_overrides(o: &BTreeMap<String, String>) -> Bindings {
        let mut b = Bindings {
            map: ACTIONS
                .iter()
                .map(|(id, def, _)| (*id, Combo::parse(def)))
                .collect(),
        };
        for (id, text) in o {
            let Some(id) = ACTIONS.iter().map(|a| a.0).find(|a| a == id) else {
                continue;
            };
            let combo = if text.trim().is_empty() {
                None
            } else {
                match Combo::parse(text) {
                    Some(c) => Some(c),
                    None => continue,
                }
            };
            let _ = b.set(id, combo);
        }
        b
    }

    /// Abweichungen von der Vorgabe (für `settings.json`).
    pub fn overrides(&self) -> BTreeMap<String, String> {
        let def = Bindings {
            map: ACTIONS
                .iter()
                .map(|(id, d, _)| (*id, Combo::parse(d)))
                .collect(),
        };
        self.map
            .iter()
            .zip(&def.map)
            .filter(|(a, d)| a.1 != d.1)
            .map(|(a, _)| (a.0.to_owned(), a.1.map(|c| c.to_text()).unwrap_or_default()))
            .collect()
    }

    /// Taste der Aktion `id`.
    pub fn combo(&self, id: &str) -> Option<Combo> {
        self.map.iter().find(|a| a.0 == id).and_then(|a| a.1)
    }

    /// Anzeige der Taste von `id` („“ ohne Taste).
    pub fn label(&self, id: &str) -> String {
        self.combo(id).map(|c| c.label()).unwrap_or_default()
    }

    /// Aktion zur gedrückten Taste.
    pub fn action(&self, key: Key, m: KeyModifiers) -> Option<&'static str> {
        self.map
            .iter()
            .find(|a| a.1.is_some_and(|c| c.matches(key, m)))
            .map(|a| a.0)
    }

    /// Wem gehört `c` außer `id`?
    pub fn conflict(&self, id: &str, c: Combo) -> Option<Conflict> {
        if RESERVED
            .iter()
            .filter_map(|r| Combo::parse(r))
            .any(|r| r == c)
        {
            return Some(Conflict::Reserved);
        }
        self.map
            .iter()
            .find(|a| a.0 != id && a.1 == Some(c))
            .map(|a| Conflict::Action(a.0))
    }

    /// Belegt `id` neu (`None` = keine Taste); bei Konflikt unverändert.
    pub fn set(&mut self, id: &str, c: Option<Combo>) -> Result<(), Conflict> {
        if let Some(c) = c {
            if let Some(k) = self.conflict(id, c) {
                return Err(k);
            }
        }
        if let Some(a) = self.map.iter_mut().find(|a| a.0 == id) {
            a.1 = c;
        }
        Ok(())
    }

    /// Alle auf die Vorgabe.
    pub fn reset(&mut self) {
        *self = Bindings::default();
    }
}

/// Beschriftung einer Aktion.
pub fn action_label(id: &str) -> &'static str {
    ACTIONS
        .iter()
        .find(|a| a.0 == id)
        .map_or("", |a| crate::i18n::tr(a.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: KeyModifiers = KeyModifiers {
        shift: false,
        ctrl: true,
        alt: false,
    };

    /// Jede Aktion hat eine Beschriftung in beiden Sprachen.
    #[test]
    fn action_labels_exist() {
        for (id, _, key) in ACTIONS {
            for l in crate::i18n::Lang::ALL {
                assert_ne!(crate::i18n::tr_in(l, key), key, "{id}");
            }
        }
        for k in crate::infowin::FIELD_LABELS
            .iter()
            .chain(&crate::infowin::TECH_LABELS)
            .chain(&crate::infowin::ASK_BUTTONS)
        {
            assert_ne!(crate::i18n::tr_in(crate::i18n::Lang::En, k), *k);
        }
    }

    #[test]
    fn text_round_trip() {
        for (_, d, _) in ACTIONS {
            let c = Combo::parse(d).unwrap_or_else(|| panic!("{d}"));
            assert_eq!(Combo::parse(&c.to_text()), Some(c));
        }
        assert_eq!(
            Combo::parse("ctrl+shift+F4"),
            Some(Combo {
                key: Key::F4,
                ctrl: true,
                alt: false,
                shift: true
            })
        );
        assert_eq!(Combo::parse("Ctrl+"), None);
        assert_eq!(Combo::parse("Ctrl+P").unwrap().key, Key::Char('p'));
        assert_eq!(
            Combo::parse("Shift++").unwrap(),
            Combo::plain(Key::Char('+'))
        );
    }

    #[test]
    fn defaults_match_keys() {
        let b = Bindings::default();
        assert_eq!(
            b.action(Key::Space, KeyModifiers::default()),
            Some("play_pause")
        );
        assert_eq!(b.action(Key::Right, CTRL), Some("next"));
        assert_eq!(
            b.action(Key::Right, KeyModifiers::default()),
            Some("seek_forward")
        );
        assert_eq!(b.action(Key::Char('f'), CTRL), Some("quick_search"));
        assert_eq!(b.action(Key::Char('p'), CTRL), Some("settings"));
        // „+“ mit Umschalt getippt
        let shift = KeyModifiers {
            shift: true,
            ..KeyModifiers::default()
        };
        assert_eq!(b.action(Key::Char('+'), shift), Some("volume_up"));
        assert_eq!(b.action(Key::Char('a'), CTRL), None);
        // Y3b: Umschalt unterscheidet bei Buchstaben
        let ctrl_shift = KeyModifiers {
            ctrl: true,
            shift: true,
            ..KeyModifiers::default()
        };
        assert_eq!(b.action(Key::Char('r'), CTRL), Some("record"));
        assert_eq!(b.action(Key::Char('r'), ctrl_shift), Some("radio_browser"));
        assert_eq!(
            b.combo("radio_browser").map(Combo::to_text).as_deref(),
            Some("Ctrl+Shift+r")
        );
        assert!(b.overrides().is_empty());
    }

    /// Konflikte: belegt von einer anderen Aktion oder fest; die eigene Taste ist kein
    /// Konflikt; Abweichungen werden gespeichert und wieder gelesen.
    #[test]
    fn conflicts_and_overrides() {
        let mut b = Bindings::default();
        let ctrl_f = Combo::parse("Ctrl+f").unwrap();
        assert_eq!(
            b.conflict("settings", ctrl_f),
            Some(Conflict::Action("quick_search"))
        );
        assert_eq!(
            b.set("settings", Some(ctrl_f)),
            Err(Conflict::Action("quick_search"))
        );
        assert_eq!(b.combo("settings"), Combo::parse("Ctrl+p"));
        assert_eq!(
            b.set("settings", Combo::parse("Ctrl+a")),
            Err(Conflict::Reserved)
        );
        assert_eq!(
            b.set("settings", Combo::parse("Delete")),
            Err(Conflict::Reserved)
        );
        assert_eq!(b.conflict("quick_search", ctrl_f), None);
        // frei machen und neu vergeben
        b.set("quick_search", None).unwrap();
        b.set("settings", Some(ctrl_f)).unwrap();
        assert_eq!(b.action(Key::Char('f'), CTRL), Some("settings"));
        let o = b.overrides();
        assert_eq!(o.get("settings").map(String::as_str), Some("Ctrl+f"));
        assert_eq!(o.get("quick_search").map(String::as_str), Some(""));
        assert_eq!(Bindings::from_overrides(&o), b);
        // widersprüchliche Datei: zweite Belegung derselben Taste bleibt bei der Vorgabe
        let mut bad = BTreeMap::new();
        bad.insert("settings".to_owned(), "Space".to_owned());
        bad.insert("info".to_owned(), "nicht lesbar".to_owned());
        let b = Bindings::from_overrides(&bad);
        assert_eq!(b.combo("settings"), Combo::parse("Ctrl+p"));
        assert_eq!(b.combo("info"), Some(Combo::plain(Key::F4)));
        b.clone().reset();
    }
}
