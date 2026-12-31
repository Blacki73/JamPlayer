//! Texte, die die Engine selbst zeichnet (nicht aus dem Skin): Köpfe der Vorgabe-Spalten der
//! Bibliothekstabelle (`skin-list-controls.md` §3.2) und der Hinweistext eines leeren
//! `SearchEdit` (§2.1). Ohne Angabe gelten die englischen Vorgaben ([`crate::ML_COLUMNS`],
//! [`crate::SEARCH_HINT`]); das Programm setzt sie in der Sprache seiner Oberfläche
//! (Rückfrage 524).

use std::sync::{Arc, RwLock};

use crate::{ML_COLUMNS, SEARCH_HINT};

/// Übersetzte Texte; Felder in der Reihenfolge von [`crate::ML_COLUMNS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTexts {
    /// Spaltenköpfe der Tabelle
    pub columns: [String; ML_COLUMNS.len()],
    /// Hinweistext des leeren Suchfelds
    pub search_hint: String,
    /// BUG-119 (`skin-library.md` §3e): Hinweis der Playlist, wenn die Schnellsuche nichts
    /// findet
    pub no_results: String,
}

/// Englische Vorgabe für [`UiTexts::no_results`].
pub const NO_RESULTS: &str = "No results matching search query";

impl Default for UiTexts {
    fn default() -> Self {
        UiTexts {
            columns: ML_COLUMNS.map(|c| c.0.to_owned()),
            search_hint: SEARCH_HINT.to_owned(),
            no_results: NO_RESULTS.to_owned(),
        }
    }
}

static TEXTS: RwLock<Option<Arc<UiTexts>>> = RwLock::new(None);

/// Texte für alle Formulare setzen (`None` = englische Vorgaben).
pub fn set_ui_texts(texts: Option<UiTexts>) {
    if let Ok(mut t) = TEXTS.write() {
        *t = texts.map(Arc::new);
    }
}

/// Aktuelle Texte.
pub fn ui_texts() -> Arc<UiTexts> {
    TEXTS
        .read()
        .ok()
        .and_then(|t| t.clone())
        .unwrap_or_else(|| Arc::new(UiTexts::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_english() {
        let d = UiTexts::default();
        assert_eq!(d.columns[1], "File Name");
        assert_eq!(d.search_hint, "Quick search");
    }
}
