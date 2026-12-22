//! Geteilte Zeichenketten (X1, Antwort 237 Stufe 1): Werte, die viele Titel gemeinsam haben
//! (Interpret, Album, Genre, Jahr, Format, Ordner und ihre kleingeschriebenen Schlüssel),
//! liegen je Bibliothek nur einmal im Speicher.
//!
//! - [`Sym`] ist eine unveränderliche, geteilte Zeichenkette (`Arc<str>`); sie verhält sich
//!   wie `&str` (Vergleich, Hash, Ordnung nach dem Inhalt) und wird in JSON als Text
//!   geschrieben.
//! - [`Interner`] gibt für gleiche Inhalte dieselbe [`Sym`] zurück. Ein Wert ändert sich nie
//!   an Ort und Stelle: ein Titel bekommt bei einer Änderung eine andere [`Sym`], die übrigen
//!   behalten ihre. Nicht mehr benutzte Werte entfernt [`Interner::prune`].
//! - Beim Laden ([`with_pool`]) teilen sich die gelesenen Werte die Zeichenketten schon beim
//!   Lesen, ohne Zwischenkopien.

use std::borrow::Borrow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Geteilte, unveränderliche Zeichenkette.
#[derive(Clone)]
pub struct Sym(Arc<str>);

fn empty() -> &'static Arc<str> {
    static EMPTY: OnceLock<Arc<str>> = OnceLock::new();
    EMPTY.get_or_init(|| Arc::from(""))
}

impl Sym {
    /// Neue, nicht geteilte Zeichenkette (beim Übernehmen in die Bibliothek wird geteilt).
    pub fn new(s: &str) -> Sym {
        if s.is_empty() {
            Sym::default()
        } else {
            Sym(Arc::from(s))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Dieselbe gespeicherte Zeichenkette (nicht nur derselbe Inhalt)?
    pub fn ptr_eq(a: &Sym, b: &Sym) -> bool {
        Arc::ptr_eq(&a.0, &b.0)
    }
}

impl Default for Sym {
    fn default() -> Self {
        Sym(empty().clone())
    }
}

impl Deref for Sym {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for Sym {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Sym {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Sym {
    fn eq(&self, other: &Sym) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl Eq for Sym {}

impl PartialEq<str> for Sym {
    fn eq(&self, other: &str) -> bool {
        &*self.0 == other
    }
}

impl PartialEq<&str> for Sym {
    fn eq(&self, other: &&str) -> bool {
        &*self.0 == *other
    }
}

impl PartialEq<String> for Sym {
    fn eq(&self, other: &String) -> bool {
        *self.0 == **other
    }
}

impl PartialEq<Sym> for &str {
    fn eq(&self, other: &Sym) -> bool {
        *self == &*other.0
    }
}

impl PartialOrd for Sym {
    fn partial_cmp(&self, other: &Sym) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Sym {
    fn cmp(&self, other: &Sym) -> Ordering {
        self.0.cmp(&other.0)
    }
}

impl Hash for Sym {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (*self.0).hash(h);
    }
}

impl fmt::Debug for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl fmt::Display for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&*self.0, f)
    }
}

impl From<&str> for Sym {
    fn from(s: &str) -> Sym {
        Sym::new(s)
    }
}

impl From<String> for Sym {
    fn from(s: String) -> Sym {
        if s.is_empty() {
            Sym::default()
        } else {
            Sym(Arc::from(s))
        }
    }
}

impl From<&String> for Sym {
    fn from(s: &String) -> Sym {
        Sym::new(s)
    }
}

impl From<Sym> for String {
    fn from(s: Sym) -> String {
        s.0.to_string()
    }
}

impl Serialize for Sym {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Sym {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Sym, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Sym;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("Text")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Sym, E> {
                Ok(POOL.with(|p| match p.borrow_mut().as_mut() {
                    Some(pool) => pool.intern(v),
                    None => Sym::new(v),
                }))
            }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Sym, E> {
                self.visit_str(&v)
            }
        }
        d.deserialize_str(V)
    }
}

/// Menge der geteilten Zeichenketten.
#[derive(Debug, Clone, Default)]
pub struct Interner {
    set: HashSet<Sym>,
}

impl Interner {
    /// Geteilte Zeichenkette mit dem Inhalt `s`.
    pub fn intern(&mut self, s: &str) -> Sym {
        if s.is_empty() {
            return Sym::default();
        }
        if let Some(x) = self.set.get(s) {
            return x.clone();
        }
        let x = Sym::new(s);
        self.set.insert(x.clone());
        x
    }

    /// `s` teilen: eine schon vorhandene gleiche Zeichenkette, sonst `s` selbst.
    pub fn share(&mut self, s: Sym) -> Sym {
        if s.is_empty() {
            return Sym::default();
        }
        if let Some(x) = self.set.get(s.as_str()) {
            return x.clone();
        }
        self.set.insert(s.clone());
        s
    }

    /// Kleingeschriebener, beschnittener Schlüssel zu `s`, geteilt; ist `s` schon so, dieselbe
    /// Zeichenkette.
    pub fn key_of(&mut self, s: &Sym) -> Sym {
        let t = s.trim();
        if t.len() == s.len() && !t.chars().any(char::is_uppercase) {
            return self.share(s.clone());
        }
        self.intern(&t.to_lowercase())
    }

    /// Anzahl der geteilten Zeichenketten.
    pub fn len(&self) -> usize {
        self.set.len()
    }

    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    /// Zeichenketten entfernen, die nur noch hier verwendet werden; liefert ihre Zahl.
    pub fn prune(&mut self) -> usize {
        let before = self.set.len();
        self.set.retain(|s| Arc::strong_count(&s.0) > 1);
        before - self.set.len()
    }
}

thread_local! {
    static POOL: RefCell<Option<Interner>> = const { RefCell::new(None) };
}

/// `f` ausführen, während beim Lesen von [`Sym`] (serde) aus `pool` geteilt wird; liefert
/// das Ergebnis und die Menge danach.
pub fn with_pool<R>(pool: Interner, f: impl FnOnce() -> R) -> (R, Interner) {
    let old = POOL.with(|p| p.borrow_mut().replace(pool));
    let r = f();
    let pool = POOL
        .with(|p| std::mem::replace(&mut *p.borrow_mut(), old))
        .unwrap_or_default();
    (r, pool)
}

/// Enthält `hay` den kleingeschriebenen Text `needle` (ohne Groß-/Kleinschreibung)? Für
/// ASCII ohne Zwischenkopie.
pub fn contains_ci(hay: &str, needle: &str) -> bool {
    if needle.is_ascii() {
        if bytes_contain_ci(hay.as_bytes(), needle.as_bytes()) {
            return true;
        }
        if hay.is_ascii() {
            return false;
        }
    }
    hay.to_lowercase().contains(needle)
}

/// Enthält `hay` die Bytes `needle` genau so? Für kurze Texte schneller als
/// `str::contains`, das je Aufruf erst einen Suchautomaten aufbaut.
pub(crate) fn bytes_contain(hay: &[u8], needle: &[u8]) -> bool {
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    if needle.len() > hay.len() {
        return false;
    }
    let last = hay.len() - needle.len();
    let mut i = 0;
    while i <= last {
        match hay[i..=last].iter().position(|&c| c == first) {
            Some(k) => i += k,
            None => return false,
        }
        if &hay[i + 1..i + needle.len()] == rest {
            return true;
        }
        i += 1;
    }
    false
}

/// Enthalten die Bytes `hay` den kleingeschriebenen ASCII-Text `needle`, wobei nur
/// ASCII-Buchstaben in `hay` ohne Groß-/Kleinschreibung verglichen werden? Ohne Buchstaben
/// im Suchtext die gewöhnliche Suche.
pub(crate) fn bytes_contain_ci(hay: &[u8], needle: &[u8]) -> bool {
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    if needle.len() > hay.len() {
        return false;
    }
    if !needle.iter().any(u8::is_ascii_alphabetic) {
        return bytes_contain(hay, needle);
    }
    let up = first.to_ascii_uppercase();
    let last = hay.len() - needle.len();
    let mut i = 0;
    while i <= last {
        // nächste Stelle mit passendem ersten Zeichen
        match hay[i..=last].iter().position(|&c| c == first || c == up) {
            Some(k) => i += k,
            None => return false,
        }
        if hay[i + 1..i + needle.len()]
            .iter()
            .zip(rest)
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return true;
        }
        i += 1;
    }
    false
}

/// Vergleich ohne Groß-/Kleinschreibung (beschnitten), wie der Vergleich der
/// kleingeschriebenen Texte; für ASCII ohne Zwischenkopie.
pub fn cmp_ci(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim(), b.trim());
    if a.is_ascii() && b.is_ascii() {
        return a
            .bytes()
            .map(|c| c.to_ascii_lowercase())
            .cmp(b.bytes().map(|c| c.to_ascii_lowercase()));
    }
    a.to_lowercase().cmp(&b.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_value_same_string() {
        let mut p = Interner::default();
        let a = p.intern("Interpret A");
        let b = p.intern(&String::from("Interpret A"));
        assert!(Sym::ptr_eq(&a, &b));
        assert_eq!(a, b);
        assert_eq!(a, "Interpret A");
        let c = p.share(Sym::new("Interpret A"));
        assert!(Sym::ptr_eq(&a, &c), "fremde Kopie wird ersetzt");
        assert_eq!(p.len(), 1);
        // leere Werte teilen sich die eine leere Zeichenkette, ohne Eintrag
        assert!(Sym::ptr_eq(&p.intern(""), &Sym::default()));
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn keys_and_prune() {
        let mut p = Interner::default();
        let a = p.intern("ABBA ");
        let k = p.key_of(&a);
        assert_eq!(k, "abba");
        let low = p.intern("abba");
        assert!(Sym::ptr_eq(&k, &low));
        assert!(
            Sym::ptr_eq(&p.key_of(&low), &low),
            "schon Schlüssel: dieselbe"
        );
        assert_eq!(p.len(), 2);
        drop((a, k, low));
        assert_eq!(p.prune(), 2);
        assert!(p.is_empty());
    }

    #[test]
    fn serde_shares_inside_pool() {
        let json = r#"["Rock","Rock","Pop"]"#;
        let (v, pool) = with_pool(Interner::default(), || {
            serde_json::from_str::<Vec<Sym>>(json).unwrap()
        });
        assert!(Sym::ptr_eq(&v[0], &v[1]));
        assert_eq!(pool.len(), 2);
        assert_eq!(serde_json::to_string(&v).unwrap(), json);
        // außerhalb: keine Teilung
        let w: Vec<Sym> = serde_json::from_str(json).unwrap();
        assert!(!Sym::ptr_eq(&w[0], &w[1]));
    }

    #[test]
    fn case_insensitive_helpers() {
        assert!(contains_ci("Lied Nummer 4711", "nummer 47"));
        assert!(!contains_ci("Lied", "lieder"));
        assert!(contains_ci("ÄRZTE live", "ärzte"));
        assert!(contains_ci("x", ""));
        assert_eq!(cmp_ci(" abc", "ABD"), Ordering::Less);
        assert_eq!(cmp_ci("Über", "über"), Ordering::Equal);
    }
}
