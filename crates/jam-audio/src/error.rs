use std::fmt;

/// Fehler der Audio-Schicht.
#[derive(Debug)]
pub enum AudioError {
    Io(std::io::Error),
    /// Format oder Codec wird nicht unterstützt.
    Unsupported(String),
    /// Datenstrom beschädigt bzw. nicht dekodierbar.
    Decode(String),
    /// Ausgabegerät nicht verfügbar oder Fehler beim Öffnen.
    Output(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AudioError::Io(e) => write!(f, "E/A-Fehler: {e}"),
            AudioError::Unsupported(m) => write!(f, "nicht unterstützt: {m}"),
            AudioError::Decode(m) => write!(f, "Dekodierfehler: {m}"),
            AudioError::Output(m) => write!(f, "Ausgabefehler: {m}"),
        }
    }
}

impl std::error::Error for AudioError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AudioError::Io(e) => Some(e),
            _ => None,
        }
    }
}

/// Abgefangene Panik ([`jam_core::guard_result`], H2) als Dekodierfehler.
impl From<String> for AudioError {
    fn from(m: String) -> Self {
        AudioError::Decode(m)
    }
}

impl From<std::io::Error> for AudioError {
    fn from(e: std::io::Error) -> Self {
        AudioError::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, AudioError>;
