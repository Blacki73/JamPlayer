//! H5c: AIMP-Erweiterungen in XSPF lesen (`playlist-xspf-aimp.md` v0.1, Testfälle 1–5).
//! Alle Daten synthetisch.

use std::path::Path;
use std::time::Duration;

use jam_playlist::formats::{self, xspf};
use jam_playlist::text::DEFAULT_FALLBACK;
use jam_playlist::{Location, Range};

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<playlist version="1" xmlns="http://xspf.org/ns/0/" xmlns:aimp="http://www.aimp.ru/playlist/ns/0/">"#;

fn track(loc: &str, title: &str, ext: &str) -> String {
    format!("<track><location>{loc}</location><title>{title}</title>{ext}</track>")
}

fn aimp_track(inner: &str) -> String {
    format!(r#"<extension application="http://www.aimp.ru/playlist/track/0">{inner}</extension>"#)
}

/// Testfall 1: Zusammenfassung mit `Name` und `PlaybackCursor` 1, drei Einträge.
#[test]
fn summary_name_and_cursor() {
    let text = format!(
        r#"{HEAD}
  <extension application="http://www.aimp.ru/playlist/summary/0">
    <aimp:prop name="ID">{{X}}</aimp:prop>
    <aimp:prop name="Name">Aus AIMP</aimp:prop>
    <aimp:prop name="PlaybackCursor">1</aimp:prop>
    <aimp:prop name="Fremd">x</aimp:prop>
  </extension>
  <extension application="http://www.aimp.ru/playlist/settings/0">
    <aimp:prop name="Flags">2047</aimp:prop>
  </extension>
  <trackList>{}{}{}</trackList>
</playlist>"#,
        track("file:///m/a.wav", "A", ""),
        track("file:///m/b.wav", "B", ""),
        track("file:///m/c.wav", "C", "")
    );
    let p = xspf::parse_list(&text, Path::new("/m")).unwrap();
    assert_eq!(p.name.as_deref(), Some("Aus AIMP"));
    assert_eq!(p.cursor, Some(1));
    assert_eq!(p.entries.len(), 3);
    // `<title>` der Playlist geht vor [UNBESTÄTIGT, Vorschlag der Spec]
    let with_title = text.replace("<trackList>", "<title>Eigener Titel</title><trackList>");
    let p = xspf::parse_list(&with_title, Path::new("/m")).unwrap();
    assert_eq!(p.name.as_deref(), Some("Eigener Titel"));
    // über `read_list` (Datei)
    let d = std::env::temp_dir().join(format!("jam-xspf-aimp-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("liste.xspf");
    std::fs::write(&f, &text).unwrap();
    let l = formats::read_list(&f, DEFAULT_FALLBACK).unwrap();
    assert_eq!((l.name.as_deref(), l.cursor), (Some("Aus AIMP"), Some(1)));
    let _ = std::fs::remove_dir_all(&d);
}

/// Testfall 2: `clipStart` 10,5 und `clipFinish` 70,5 → Ausschnitt 60 s ab 10,5 s.
/// Testfall 5: `clipStart` ohne `clipFinish` → ganze Datei.
#[test]
fn clip_range() {
    let text = format!(
        "{HEAD}<trackList>{}{}</trackList></playlist>",
        track(
            "file:///m/cue.flac",
            "Teil",
            &aimp_track(
                "<aimp:clipStart>10.5</aimp:clipStart><aimp:clipFinish>70.5</aimp:clipFinish>\
                 <aimp:bits>16</aimp:bits><aimp:size>123</aimp:size>"
            )
        ),
        track(
            "file:///m/ganz.flac",
            "Ganz",
            &aimp_track("<aimp:clipStart>10.5</aimp:clipStart>")
        )
    );
    let e = xspf::parse(&text, Path::new("/m")).unwrap();
    assert_eq!(
        e[0].range,
        Some(Range {
            start: Duration::from_millis(10_500),
            end: Some(Duration::from_millis(70_500)),
        })
    );
    assert_eq!(e[0].duration, Some(Duration::from_secs(60)));
    assert_eq!(e[1].range, None);
    assert_eq!(e[1].duration, None);
}

/// Testfall 3: `state` 10 → deaktiviert; `fileURI` ohne Wirkung.
/// Testfall 4: fremde `application` und fremder Namensraum → übersprungen; der Gruppentitel
/// (`…/group/0`) ersetzt nicht den Titel des Eintrags.
#[test]
fn state_file_uri_group_and_foreign() {
    let text = format!(
        r#"{HEAD}<trackList>{}{}{}</trackList></playlist>"#,
        track(
            "file:///m/a.wav",
            "A",
            &aimp_track(
                "<aimp:state>10</aimp:state><aimp:fileURI>file:///anders.wav</aimp:fileURI>"
            )
        ),
        track(
            "file:///m/b.wav",
            "B",
            r#"<extension application="http://www.aimp.ru/playlist/group/0"><aimp:title>Gruppe</aimp:title><aimp:state>2</aimp:state></extension>"#
        ),
        track(
            "file:///m/c.wav",
            "C",
            r#"<extension application="http://example.invalid/x"><x:title xmlns:x="urn:x">Fremd</x:title><location>file:///falsch</location></extension>"#
        )
    );
    let e = xspf::parse(&text, Path::new("/m")).unwrap();
    assert_eq!(e.len(), 3);
    assert!(e[0].disabled);
    assert_eq!(e[0].location, Some(Location::File("/m/a.wav".into())));
    assert!(!e[1].disabled, "Gruppenzustand 2 ist kein Eintragszustand");
    assert_eq!(e[1].title.as_deref(), Some("B"));
    assert_eq!(e[2].title.as_deref(), Some("C"));
    assert_eq!(e[2].location, Some(Location::File("/m/c.wav".into())));
}
