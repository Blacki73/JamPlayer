//! ID3v2-Tag aus rohen Bytes (F4): DSF/DSDIFF und Rohströme (AC-3, DTS) tragen ein ID3v2, das
//! `lofty` nur aus bekannten Behältern liest. Die Bytes werden deshalb in einen minimalen
//! WAVE-Behälter mit `ID3 `-Chunk gepackt und von `lofty` als WAVE gelesen.

use std::io::Cursor;

use lofty::config::{ParseOptions, ParsingMode};
use lofty::file::AudioFile;
use lofty::iff::wav::WavFile;
use lofty::tag::Tag;

/// Länge eines ID3v2-Tags am Anfang von `head` (Kopf + Inhalt + Fußzeile), sonst 0.
pub fn id3v2_len(head: &[u8]) -> usize {
    if head.len() >= 10 && &head[..3] == b"ID3" {
        let size = head[6..10]
            .iter()
            .fold(0usize, |a, &b| (a << 7) | usize::from(b & 0x7f));
        let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
        10 + size + footer
    } else {
        0
    }
}

/// Liest ein ID3v2-Tag (`ID3…`) aus `bytes`; `None`, wenn keins da oder nicht lesbar.
pub fn parse(bytes: &[u8]) -> Option<Tag> {
    let len = id3v2_len(bytes).min(bytes.len());
    if len == 0 {
        return None;
    }
    let id3 = &bytes[..len];
    let mut w = Vec::with_capacity(len + 64);
    let pad = len % 2;
    let riff_size = 4 + (8 + 16) + 8 + (8 + len + pad);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(riff_size as u32).to_le_bytes());
    w.extend_from_slice(b"WAVE");
    w.extend_from_slice(b"fmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // Mono
    w.extend_from_slice(&8000u32.to_le_bytes());
    w.extend_from_slice(&16000u32.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&0u32.to_le_bytes());
    w.extend_from_slice(b"ID3 ");
    w.extend_from_slice(&(len as u32).to_le_bytes());
    w.extend_from_slice(id3);
    if pad == 1 {
        w.push(0);
    }
    let opts = ParseOptions::new()
        .read_properties(false)
        .parsing_mode(ParsingMode::Relaxed);
    let f = WavFile::read_from(&mut Cursor::new(w), opts).ok()?;
    f.id3v2().cloned().map(Tag::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::config::WriteOptions;
    use lofty::id3::v2::Id3v2Tag;
    use lofty::tag::{Accessor, TagExt};

    #[test]
    fn reads_tag_from_bytes() {
        let mut t = Id3v2Tag::default();
        t.set_title("Titel".into());
        t.set_artist("Künstler".into());
        let mut bytes = Vec::new();
        t.dump_to(&mut bytes, WriteOptions::default()).unwrap();
        assert_eq!(id3v2_len(&bytes), bytes.len());
        bytes.extend_from_slice(b"rest");
        let tag = parse(&bytes).expect("Tag");
        assert_eq!(tag.title().as_deref(), Some("Titel"));
        assert_eq!(tag.artist().as_deref(), Some("Künstler"));
        assert!(parse(b"nichts").is_none());
    }
}
