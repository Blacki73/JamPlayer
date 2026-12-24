//! zlib-Ströme (RFC 1950) über `miniz_oxide`, mit Größenbegrenzung und Prüfsummenkontrolle.

use miniz_oxide::inflate::stream::{inflate, InflateState};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

/// Fehler beim Entpacken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InflateError {
    /// Strom endet vor seinem Ende (Eingabe zu kurz).
    Truncated,
    /// Strom beschädigt (Deflate-Fehler oder Adler-32 falsch).
    Corrupt,
    /// Entpackte Daten überschreiten die Obergrenze.
    TooLarge,
}

impl std::fmt::Display for InflateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            InflateError::Truncated => "zlib-Strom unvollständig",
            InflateError::Corrupt => "zlib-Strom beschädigt (Deflate-Daten oder Adler-32)",
            InflateError::TooLarge => "zlib-Strom liefert mehr Daten als erwartet",
        })
    }
}

/// Entpackt einen zlib-Strom am Anfang von `input`.
///
/// Liefert die Daten und die Anzahl der verbrauchten Eingabebytes. Es werden nie mehr als
/// `limit` Bytes erzeugt; der Ausgabepuffer wächst nur mit den tatsächlich entpackten Daten.
/// Die Adler-32-Prüfsumme wird geprüft.
pub(crate) fn inflate_zlib(input: &[u8], limit: usize) -> Result<(Vec<u8>, usize), InflateError> {
    // H2: unabhängig von Größenangaben der Datei nie mehr als MAX_UNPACKED
    let limit = limit.min(crate::MAX_UNPACKED);
    let mut state = InflateState::new_boxed(DataFormat::Zlib);
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut pos = 0usize;
    loop {
        let rest = input.get(pos..).unwrap_or(&[]);
        let res = inflate(&mut state, rest, &mut buf, MZFlush::None);
        pos += res.bytes_consumed;
        if out.len().saturating_add(res.bytes_written) > limit {
            return Err(InflateError::TooLarge);
        }
        out.extend_from_slice(&buf[..res.bytes_written]);
        let stalled = res.bytes_consumed == 0 && res.bytes_written == 0;
        let at_end = pos >= input.len();
        match res.status {
            Ok(MZStatus::StreamEnd) => return Ok((out, pos)),
            Ok(_) if !stalled => {}
            Ok(_) | Err(MZError::Buf) => {
                return Err(if at_end {
                    InflateError::Truncated
                } else {
                    InflateError::Corrupt
                })
            }
            Err(_) => return Err(InflateError::Corrupt),
        }
    }
}

/// Obergrenze für die Ausgabe eines Stroms der Länge `n` (Deflate erreicht höchstens ≈ 1032:1).
pub(crate) fn max_inflated(n: usize) -> usize {
    n.saturating_mul(1032).saturating_add(1024)
}

/// Packt Daten als zlib-Strom (höchste Stufe, Kopf `78 DA`).
pub(crate) fn deflate_zlib(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 9)
}
