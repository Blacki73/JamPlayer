//! Fehler- und Warnungstypen.

use std::fmt;

/// Fehler beim Lesen oder Schreiben eines Skin-Formats.
///
/// Fehler entstehen nie durch Panik: jede Längen- oder Bereichsverletzung der Eingabe wird als
/// `Error` gemeldet. `context` beschreibt die Stelle (z. B. Ressource, Chunk, Knoten).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Die Daten enden, bevor ein Feld vollständig gelesen ist.
    UnexpectedEof {
        /// Stelle, an der gelesen wurde.
        context: String,
        /// Offset (im jeweiligen Datenstrom), ab dem gelesen werden sollte.
        offset: usize,
        /// Anzahl der benötigten Bytes.
        needed: usize,
    },
    /// Die Daten verletzen die Spezifikation.
    Invalid {
        /// Stelle, an der der Fehler erkannt wurde.
        context: String,
        /// Beschreibung.
        message: String,
    },
    /// Format oder Variante wird nicht unterstützt (z. B. unbekannte Signatur).
    Unsupported(String),
}

impl Error {
    pub(crate) fn invalid(context: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Invalid {
            context: context.into(),
            message: message.into(),
        }
    }

    /// Ergänzt den Kontext um eine äußere Angabe (z. B. den Ressourcennamen).
    #[must_use]
    pub fn within(self, outer: &str) -> Self {
        match self {
            Error::UnexpectedEof {
                context,
                offset,
                needed,
            } => Error::UnexpectedEof {
                context: join(outer, &context),
                offset,
                needed,
            },
            Error::Invalid { context, message } => Error::Invalid {
                context: join(outer, &context),
                message,
            },
            Error::Unsupported(m) => Error::Unsupported(join(outer, &m)),
        }
    }

    /// Kontextangabe des Fehlers (Stelle).
    pub fn context(&self) -> &str {
        match self {
            Error::UnexpectedEof { context, .. } | Error::Invalid { context, .. } => context,
            Error::Unsupported(m) => m,
        }
    }
}

fn join(outer: &str, inner: &str) -> String {
    if inner.is_empty() {
        outer.to_owned()
    } else {
        format!("{outer}: {inner}")
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnexpectedEof {
                context,
                offset,
                needed,
            } => write!(
                f,
                "{context}: Daten enden vorzeitig (Offset {offset}, {needed} Bytes benötigt)"
            ),
            Error::Invalid { context, message } => write!(f, "{context}: {message}"),
            Error::Unsupported(m) => write!(f, "nicht unterstützt: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Ergebnis-Typ dieses Crates.
pub type Result<T> = std::result::Result<T, Error>;

/// Nicht fatale Auffälligkeit beim Lesen (z. B. übersprungene, fehlerhafte Ressource).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// Betroffene Ressource, falls zuordenbar.
    pub resource: Option<String>,
    /// Beschreibung.
    pub message: String,
}

impl Warning {
    pub(crate) fn new(resource: Option<&str>, message: impl Into<String>) -> Self {
        Warning {
            resource: resource.map(str::to_owned),
            message: message.into(),
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.resource {
            Some(r) => write!(f, "„{r}“: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}
