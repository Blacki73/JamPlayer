//! X5: Liedtext aus allen Quellen (`SYLT`, Tag mit/ohne Zeitmarken, `.lrc`) mit selbst
//! erzeugten Dateien: WAV direkt geschrieben, MP3 daraus mit `lame` (ohne `lame` übersprungen).

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::Command;

use jam_tags::fileinfo::{self, TagFields};
use jam_tags::lyrics::{self, Source};
use lofty::config::WriteOptions;
use lofty::id3::v2::{
    BinaryFrame, Frame, FrameId, Id3v2Tag, SyncTextContentType, SynchronizedTextFrame,
    TimestampFormat,
};
use lofty::tag::TagExt;
use lofty::TextEncoding;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-lyrics-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        TempDir(d)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// WAV 44,1 kHz, 16 Bit, Mono, `secs` Sekunden Stille.
fn wav(path: &Path, secs: u32) {
    let rate = 44_100u32;
    let data_len = rate * secs * 2;
    let mut v = Vec::new();
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    v.resize(v.len() + data_len as usize, 0);
    std::fs::write(path, v).unwrap();
}

/// ID3v2-Tag mit einem `SYLT`-Rahmen in die Datei schreiben.
fn put_sylt(path: &Path, format: TimestampFormat, content: &[(u32, &str)]) {
    let frame = SynchronizedTextFrame::new(
        TextEncoding::UTF8,
        *b"deu",
        format,
        SyncTextContentType::Lyrics,
        None,
        content.iter().map(|(t, s)| (*t, s.to_string())).collect(),
    );
    let bytes = frame.as_bytes(WriteOptions::default()).unwrap();
    let mut tag = Id3v2Tag::new();
    tag.insert(Frame::Binary(BinaryFrame::new(
        FrameId::Valid(Cow::Borrowed("SYLT")),
        bytes,
    )));
    tag.save_to_path(path, WriteOptions::default()).unwrap();
}

fn set_tag_lyrics(path: &Path, text: &str) {
    let info = fileinfo::read(path).unwrap();
    let fields = TagFields {
        lyrics: text.into(),
        ..info.tags.clone()
    };
    fileinfo::write_tags(path, info.stamp, &fields).unwrap();
}

fn load(path: &Path) -> lyrics::Lyrics {
    let tag = fileinfo::read(path)
        .map(|i| i.tags.lyrics)
        .unwrap_or_default();
    lyrics::load(path, &tag)
}

#[test]
fn source_order() {
    let d = TempDir::new("order");
    let w = d.0.join("lied.wav");
    wav(&w, 1);
    assert_eq!(load(&w).source, Source::None);
    // Tag ohne Zeitmarken
    set_tag_lyrics(&w, "nur Text\nzweite");
    let l = load(&w);
    assert_eq!(
        (l.source, l.synced.text.as_str()),
        (Source::Tag, "nur Text\nzweite")
    );
    assert!(!l.synced.is_timed());
    // .lrc schlägt Tag ohne Zeitmarken
    std::fs::write(
        d.0.join("lied.lrc"),
        "\u{FEFF}[00:01.00]aus Datei\n[00:02]weiter",
    )
    .unwrap();
    let l = load(&w);
    assert_eq!(l.source, Source::LrcFile);
    assert_eq!(l.synced.text, "aus Datei\nweiter");
    assert_eq!(l.synced.times, vec![(1_000, 0), (2_000, 1)]);
    // Tag mit Zeitmarken schlägt .lrc
    set_tag_lyrics(&w, "[00:00.50]aus Tag");
    let l = load(&w);
    assert_eq!(
        (l.source, l.synced.text.as_str()),
        (Source::TagTimed, "aus Tag")
    );
    // SYLT schlägt alles
    put_sylt(
        &w,
        TimestampFormat::MS,
        &[(250, "Sylt eins"), (1_500, "Sylt zwei")],
    );
    let l = load(&w);
    assert_eq!(l.source, Source::Sylt, "{l:?}");
    assert_eq!(l.synced.text, "Sylt eins\nSylt zwei");
    assert_eq!(l.synced.times, vec![(250, 0), (1_500, 1)]);
}

#[test]
fn lrc_file_upper_case_and_latin1() {
    let d = TempDir::new("upper");
    let w = d.0.join("x.wav");
    wav(&w, 1);
    std::fs::write(d.0.join("x.LRC"), b"[00:03]M\xFCde").unwrap();
    let l = load(&w);
    assert_eq!(
        (l.source, l.synced.text.as_str()),
        (Source::LrcFile, "Müde")
    );
}

#[test]
fn sylt_in_mpeg_frames() {
    let d = TempDir::new("mpeg");
    let w = d.0.join("q.wav");
    wav(&w, 2);
    let mp3 = d.0.join("q.mp3");
    match Command::new("lame")
        .args(["--quiet", "-b", "128"])
        .arg(&w)
        .arg(&mp3)
        .status()
    {
        Ok(s) => assert!(s.success()),
        Err(_) => {
            eprintln!("lame fehlt – übersprungen");
            return;
        }
    }
    // 44,1 kHz, MPEG-1 Layer III: 1152 Samples je Frame → Frame 100 ≈ 2612 ms
    put_sylt(
        &mp3,
        TimestampFormat::MPEG,
        &[(0, "Anfang"), (100, "Frame hundert")],
    );
    let l = load(&mp3);
    assert_eq!(l.source, Source::Sylt);
    assert_eq!(l.synced.times, vec![(0, 0), (2_612, 1)]);
    // Millisekunden in MP3
    put_sylt(&mp3, TimestampFormat::MS, &[(10, "a"), (20, "b")]);
    assert_eq!(load(&mp3).synced.times, vec![(10, 0), (20, 1)]);
}
