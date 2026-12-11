use std::path::PathBuf;

use jam_playlist::formats::{self, Format};
use jam_playlist::{Entry, Location};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jam-playlist-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn legacy_codepage_and_m3u8() {
    let d = tmp("enc");
    // „Привет.mp3“ in Windows-1251
    std::fs::write(d.join("a.m3u"), b"\xCF\xF0\xE8\xE2\xE5\xF2.mp3\n").unwrap();
    let e = formats::read(&d.join("a.m3u"), encoding_rs::WINDOWS_1251).unwrap();
    assert_eq!(e[0].location, Some(Location::File(d.join("Привет.mp3"))));
    // gleiche Bytes als .m3u8 → kein Fallback (UTF-8 mit Ersatzzeichen)
    std::fs::write(d.join("a.m3u8"), b"\xCF\xF0.mp3\n").unwrap();
    let e = formats::read(&d.join("a.m3u8"), encoding_rs::WINDOWS_1251).unwrap();
    assert_eq!(
        e[0].location,
        Some(Location::File(d.join("\u{FFFD}\u{FFFD}.mp3")))
    );
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn write_read_all_writable_formats() {
    let d = tmp("rt");
    let entries = vec![
        Entry {
            title: Some("Lied".into()),
            duration: Some(std::time::Duration::from_secs(90)),
            ..Entry::file(d.join("sub/ä b.flac"))
        },
        Entry::url("http://example.invalid/stream"),
        Entry::file("/anderswo/x.ogg"),
    ];
    for ext in ["m3u", "m3u8", "pls", "xspf"] {
        let p = d.join(format!("liste.{ext}"));
        assert!(Format::from_path(&p).unwrap().writable());
        formats::write(&p, &entries).unwrap();
        let back = formats::read(&p, jam_playlist::text::DEFAULT_FALLBACK).unwrap();
        assert_eq!(back.len(), 3, "{ext}");
        for (a, b) in back.iter().zip(&entries) {
            assert_eq!(a.location, b.location, "{ext}");
            assert_eq!(a.title, b.title, "{ext}");
            assert_eq!(a.duration, b.duration, "{ext}");
        }
    }
    let text = std::fs::read_to_string(d.join("liste.m3u8")).unwrap();
    assert!(
        text.contains("\nsub/ä b.flac\n"),
        "relativ gespeichert: {text}"
    );
    assert!(formats::write(&d.join("x.cue"), &entries).is_err());
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn cue_tracks_export_as_sheet_reference() {
    let d = tmp("cue");
    std::fs::write(
        d.join("disc.cue"),
        "FILE \"disc.flac\" WAVE\n TRACK 01 AUDIO\n  TITLE \"A\"\n  INDEX 01 00:00:00\n TRACK 02 AUDIO\n  TITLE \"B\"\n  INDEX 01 01:00:00\n",
    )
    .unwrap();
    let mut entries =
        formats::read(&d.join("disc.cue"), jam_playlist::text::DEFAULT_FALLBACK).unwrap();
    assert_eq!(
        entries[0].cue_sheet.as_deref(),
        Some(d.join("disc.cue").as_path())
    );
    entries.insert(1, Entry::file(d.join("dazwischen.ogg")));
    entries.push(Entry::file(d.join("danach.ogg")));
    for ext in ["m3u8", "pls", "xspf"] {
        let p = d.join(format!("l.{ext}"));
        formats::write(&p, &entries).unwrap();
        let back = formats::read(&p, jam_playlist::text::DEFAULT_FALLBACK).unwrap();
        let names: Vec<String> = back.iter().map(|e| e.display_name()).collect();
        // A, Zwischentitel, dann wieder das ganze Sheet (A, B), danach
        assert_eq!(
            names,
            ["A", "B", "dazwischen.ogg", "A", "B", "danach.ogg"],
            "{ext}"
        );
        assert!(back[1].range.is_some());
    }
    std::fs::remove_dir_all(d).unwrap();
}
