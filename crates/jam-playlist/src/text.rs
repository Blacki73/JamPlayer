//! Textdekodierung für Playlist-Dateien.

use encoding_rs::Encoding;

/// Dekodiert Text: BOM (UTF-8/UTF-16) hat Vorrang, dann gültiges UTF-8, sonst `fallback`.
///
/// Ältere M3U/CUE-Dateien sind oft in einer Windows-Codepage gespeichert. Welche das Original als
/// Vorgabe annimmt, ist [UNBESTÄTIGT]; die Wahl liegt beim Aufrufer.
pub fn decode(bytes: &[u8], fallback: &'static Encoding) -> String {
    if let Some((enc, bom)) = Encoding::for_bom(bytes) {
        return enc
            .decode_without_bom_handling(&bytes[bom..])
            .0
            .into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => fallback.decode_without_bom_handling(bytes).0.into_owned(),
    }
}

/// Vorgabe für Dateien ohne BOM, die kein gültiges UTF-8 sind.
pub const DEFAULT_FALLBACK: &Encoding = encoding_rs::WINDOWS_1252;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_bom_utf8_and_fallback() {
        assert_eq!(
            decode(b"\xEF\xBB\xBFgr\xC3\xBC\xC3\x9F", DEFAULT_FALLBACK),
            "grüß"
        );
        assert_eq!(decode(b"\xFF\xFEa\x00\xFC\x00", DEFAULT_FALLBACK), "aü");
        assert_eq!(decode("grüß".as_bytes(), DEFAULT_FALLBACK), "grüß");
        assert_eq!(decode(b"gr\xFC\xDF", DEFAULT_FALLBACK), "grüß");
        assert_eq!(decode(b"\xCF\xF0\xE8", encoding_rs::WINDOWS_1251), "При");
    }
}
