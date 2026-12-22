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

/// X2: Export und Import mit Umlauten, Leerzeichen, relativen Pfaden (unterhalb des
/// Zielordners) und absoluten Pfaden (anderswo); fehlende Dateien bleiben Einträge.
#[test]
fn export_import_umlauts_spaces_relative() {
    use std::time::Duration;
    let d = tmp("x2");
    let music = d.join("Meine Musik");
    std::fs::create_dir_all(&music).unwrap();
    let entries = vec![
        Entry {
            title: Some("Schrei nach Liebe".into()),
            artist: Some("Die Ärzte".into()),
            album: Some("Die Bestie in Menschengestalt".into()),
            duration: Some(Duration::from_millis(250_000)),
            ..Entry::file(music.join("Ärzte/01 Schrei nach Liebe.mp3"))
        },
        Entry {
            title: Some("Grüße aus Köln".into()),
            duration: Some(Duration::from_secs(61)),
            ..Entry::file(music.join("Gemischt/ä ö ü ß.flac"))
        },
        // außerhalb des Zielordners: absolut
        Entry {
            title: Some("Fern".into()),
            artist: Some("Niemand".into()),
            ..Entry::file("/anderswo/mit Leerzeichen/x.ogg")
        },
    ];
    for ext in ["m3u8", "xspf", "pls"] {
        let p = music.join(format!("Export {ext}.{ext}"));
        formats::write(&p, &entries).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        let back = formats::read(&p, jam_playlist::text::DEFAULT_FALLBACK).unwrap();
        assert_eq!(back.len(), 3, "{ext}: fehlende Dateien bleiben");
        for (a, b) in back.iter().zip(&entries) {
            assert_eq!(a.location, b.location, "{ext}");
            assert_eq!(
                a.duration.map(|d| d.as_secs()),
                b.duration.map(|d| d.as_secs()),
                "{ext}"
            );
        }
        match ext {
            "m3u8" => {
                assert!(text.starts_with("#EXTM3U\n"), "{text}");
                assert!(
                    text.contains(
                        "#EXTINF:250,Die Ärzte - Schrei nach Liebe\nÄrzte/01 Schrei nach Liebe.mp3\n"
                    ),
                    "{text}"
                );
                assert!(
                    text.contains("\n/anderswo/mit Leerzeichen/x.ogg\n"),
                    "{text}"
                );
                assert_eq!(back[0].artist.as_deref(), Some("Die Ärzte"));
                assert_eq!(back[0].title.as_deref(), Some("Schrei nach Liebe"));
                assert_eq!(back[1].title.as_deref(), Some("Grüße aus Köln"));
            }
            "xspf" => {
                assert!(text.contains("<location>file://"), "{text}");
                assert!(text.contains("Meine%20Musik/%C3%84rzte/01%20Schrei%20nach%20Liebe.mp3"));
                assert!(text.contains("<creator>Die Ärzte</creator>"));
                assert!(text.contains("<album>Die Bestie in Menschengestalt</album>"));
                assert!(text.contains("<duration>250000</duration>"));
                for (a, b) in back.iter().zip(&entries) {
                    assert_eq!(
                        (&a.title, &a.artist, &a.album),
                        (&b.title, &b.artist, &b.album)
                    );
                }
            }
            _ => {
                assert!(
                    text.contains("File1=Ärzte/01 Schrei nach Liebe.mp3\n"),
                    "{text}"
                );
                assert!(
                    text.contains("File3=/anderswo/mit Leerzeichen/x.ogg\n"),
                    "{text}"
                );
            }
        }
        // verschoben samt Musik: relative Verweise folgen, absolute bleiben
        if ext != "xspf" {
            let moved = d.join("Kopie");
            std::fs::create_dir_all(&moved).unwrap();
            let q = moved.join(p.file_name().unwrap());
            std::fs::copy(&p, &q).unwrap();
            let back = formats::read(&q, jam_playlist::text::DEFAULT_FALLBACK).unwrap();
            assert_eq!(
                back[1].location,
                Some(Location::File(moved.join("Gemischt/ä ö ü ß.flac"))),
                "{ext}"
            );
            assert_eq!(back[2].location, entries[2].location);
        }
    }
    // Dateien anderer Programme: .m3u in Latin-1 mit Windows-Trennern, XSPF mit relativer
    // URI, PLS mit Titel
    std::fs::write(
        music.join("alt.m3u"),
        b"#EXTM3U\r\n#EXTINF:61,K\xFCnstler - Gr\xFC\xDFe\r\nGemischt\\\xE4 \xF6 \xFC \xDF.flac\r\n..\\Kopie\\fehlt.mp3\r\n",
    )
    .unwrap();
    let e = formats::read(&music.join("alt.m3u"), jam_playlist::text::DEFAULT_FALLBACK).unwrap();
    assert_eq!(e[0].location, entries[1].location);
    assert_eq!(e[0].artist.as_deref(), Some("Künstler"));
    assert_eq!(e[0].title.as_deref(), Some("Grüße"));
    assert_eq!(e[0].duration, Some(Duration::from_secs(61)));
    assert_eq!(
        e[1].location,
        Some(Location::File(d.join("Kopie/fehlt.mp3")))
    );
    std::fs::write(
        music.join("rel.xspf"),
        "<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\"><trackList><track><location>Gemischt/%C3%A4%20%C3%B6%20%C3%BC%20%C3%9F.flac</location><title>T</title><duration>1500</duration></track></trackList></playlist>",
    )
    .unwrap();
    let e = formats::read(
        &music.join("rel.xspf"),
        jam_playlist::text::DEFAULT_FALLBACK,
    )
    .unwrap();
    assert_eq!(e[0].location, entries[1].location);
    assert_eq!(e[0].duration, Some(Duration::from_millis(1500)));
    std::fs::write(
        music.join("x.pls"),
        "[playlist]\nFile1=Gemischt/ä ö ü ß.flac\nTitle1=Grüße\nLength1=61\nNumberOfEntries=1\n",
    )
    .unwrap();
    let e = formats::read(&music.join("x.pls"), jam_playlist::text::DEFAULT_FALLBACK).unwrap();
    assert_eq!(e[0].location, entries[1].location);
    assert_eq!(e[0].title.as_deref(), Some("Grüße"));
    std::fs::remove_dir_all(d).unwrap();
}
