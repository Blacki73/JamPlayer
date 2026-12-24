//! X6/H5c: `.aimppl4` lesen (`playlist-aimppl.md` v0.1/v0.2, Testfälle), Dateien synthetisch erzeugt.

use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_playlist::formats::{self, Format};
use jam_playlist::text::DEFAULT_FALLBACK;
use jam_playlist::Location;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-aimppl-{tag}-{}", std::process::id()));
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

/// UTF-16 LE mit BOM, Zeilen mit CRLF.
fn utf16(lines: &[String]) -> Vec<u8> {
    let text = lines.join("\r\n") + "\r\n";
    let mut out = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

/// Eintragszeile mit 27 Feldern wie beobachtet.
fn line(path: &str, title: &str, artist: &str, track: &str, ms: u32) -> String {
    let mut f = vec![String::new(); 27];
    f[0] = path.into();
    f[1] = title.into();
    f[2] = artist.into();
    f[6] = "2026".into();
    f[7] = track.into();
    f[11] = "1411".into();
    f[12] = "2".into();
    f[13] = "44100".into();
    f[14] = ms.to_string();
    f[15] = "16758158".into();
    f[16] = "0".into();
    f[17] = "1".into();
    f[22] = "16".into();
    f[24] = "WAV".into();
    f.join("|")
}

fn win(p: &Path) -> String {
    format!("Z:{}", p.display()).replace('/', "\\")
}

#[test]
fn five_entries_group_header_bom_crlf() {
    let d = TempDir::new("five");
    let audio = d.0.join("audio");
    std::fs::create_dir_all(&audio).unwrap();
    let mut lines = vec![
        "#-----SUMMARY-----#".to_string(),
        "ID={B2729D85-2F1E-4D01-9AA5-CE2D6B728FB3}".into(),
        "Name=Default".into(),
        "NameIsAutoSet=0".into(),
        "ContentDuration=475000".into(),
        "ContentFiles=5".into(),
        "PlaybackCursor=0".into(),
        String::new(),
        "#-----SETTINGS-----#".into(),
        "Flags=2047".into(),
        "FormatMainLine=%IF(%Artist,%Artist - %Title,%Title)".into(),
        String::new(),
        "#-----CONTENT-----#".into(),
        format!("-{}", win(&audio)),
    ];
    for k in 1..=5 {
        let p = audio.join(format!("0{k} Lied.wav"));
        std::fs::write(&p, b"").unwrap();
        lines.push(line(
            &win(&p),
            &format!("Lied {k}"),
            "Ich",
            &k.to_string(),
            95_000,
        ));
    }
    let file = d.0.join("Default.aimppl4");
    std::fs::write(&file, utf16(&lines)).unwrap();
    assert_eq!(Format::from_path(&file), Some(Format::Aimppl4));
    assert!(!Format::Aimppl4.writable());
    let p = formats::read_list(&file, DEFAULT_FALLBACK).unwrap();
    assert_eq!(p.name.as_deref(), Some("Default"));
    assert_eq!(p.cursor, Some(0));
    assert_eq!(p.entries.len(), 5);
    let e = &p.entries[2];
    assert_eq!(e.location, Some(Location::File(audio.join("03 Lied.wav"))));
    assert_eq!(e.title.as_deref(), Some("Lied 3"));
    assert_eq!(e.artist.as_deref(), Some("Ich"));
    assert_eq!(e.date.as_deref(), Some("2026"));
    assert_eq!(e.track_number, Some(3));
    assert_eq!(e.duration, Some(Duration::from_secs(95)));
    // auch über read() (Einträge)
    assert_eq!(formats::read(&file, DEFAULT_FALLBACK).unwrap().len(), 5);
}

#[test]
fn underscore_title_empty_list_utf8_missing_and_short() {
    let d = TempDir::new("cases");
    // `_` bleibt `_`; nicht vorhandene Datei (anderes Laufwerk) → umgesetzter Pfad
    let lines = vec![
        "#-----SUMMARY-----#".to_string(),
        "Name=Sonderfälle \"&;\"".into(),
        "PlaybackCursor=-1".into(),
        "#-----CONTENT-----#".into(),
        line("C:\\Musik\\fehlt.wav", "Pipe_Test", "Ärger & Co", "", 0),
    ];
    let file = d.0.join("a.aimppl4");
    std::fs::write(&file, utf16(&lines)).unwrap();
    let p = formats::read_list(&file, DEFAULT_FALLBACK).unwrap();
    assert_eq!(p.name.as_deref(), Some("Sonderfälle \"&;\""));
    assert_eq!(p.cursor, None);
    let e = &p.entries[0];
    assert_eq!(e.title.as_deref(), Some("Pipe_Test"));
    assert_eq!(e.artist.as_deref(), Some("Ärger & Co"));
    assert_eq!(e.duration, None);
    let path = PathBuf::from("/Musik/fehlt.wav");
    assert_eq!(e.location, Some(Location::File(path.clone())));
    assert!(!path.exists());
    // leere Playlist (kein CONTENT)
    let empty = d.0.join("leer.aimppl4");
    let lines = ["#-----SUMMARY-----#".to_string(), "Name=Leer".into()];
    std::fs::write(&empty, utf16(&lines)).unwrap();
    let p = formats::read_list(&empty, DEFAULT_FALLBACK).unwrap();
    assert_eq!((p.name.as_deref(), p.entries.len()), (Some("Leer"), 0));
    // UTF-8 ohne BOM, LF; Zeile mit 20 Feldern
    let short = format!(
        "#-----SUMMARY-----#\nName=Kurz\n#-----CONTENT-----#\n{}\n",
        line("Z:\\x\\ü.wav", "Grüße", "", "4", 1_000)
            .split('|')
            .take(20)
            .collect::<Vec<_>>()
            .join("|")
    );
    let f8 = d.0.join("kurz.aimppl4");
    std::fs::write(&f8, short).unwrap();
    let p = formats::read_list(&f8, DEFAULT_FALLBACK).unwrap();
    assert_eq!(p.name.as_deref(), Some("Kurz"));
    assert_eq!(p.entries[0].title.as_deref(), Some("Grüße"));
    assert_eq!(p.entries[0].track_number, Some(4));
    assert_eq!(p.entries[0].duration, Some(Duration::from_secs(1)));
    // ohne Name: kein Name (der Aufrufer nimmt den Dateinamen)
    let noname = d.0.join("ohne.aimppl4");
    std::fs::write(&noname, "#-----CONTENT-----#\r\nZ:\\a.wav|T\r\n").unwrap();
    assert_eq!(
        formats::read_list(&noname, DEFAULT_FALLBACK).unwrap().name,
        None
    );
}

#[test]
fn neighbour_folder_wins_for_other_drive() {
    let d = TempDir::new("nb");
    let lists = d.0.join("Sammlung");
    std::fs::create_dir_all(lists.join("Album")).unwrap();
    std::fs::write(lists.join("Album/t.wav"), b"").unwrap();
    let file = lists.join("liste.aimppl4");
    let lines = [
        "#-----CONTENT-----#".to_string(),
        line("E:\\Platte\\Sammlung\\Album\\t.wav", "T", "", "", 1),
    ];
    std::fs::write(&file, utf16(&lines)).unwrap();
    let p = formats::read_list(&file, DEFAULT_FALLBACK).unwrap();
    assert_eq!(
        p.entries[0].location,
        Some(Location::File(lists.join("Album/t.wav")))
    );
}

/// v0.2 (SDK-Doku): Feld 18 = 0 → deaktiviert, Felder 21/22 → Texter/Stimmung, `+`-Gruppenkopf
/// (zugeklappt) und `PREIMAGE` entfallen, `Flags`/`Shuffled` werden gemerkt.
#[test]
fn v02_switch_lyricist_mood_preimage_flags() {
    let d = TempDir::new("v02");
    let mut a = vec![String::new(); 27];
    a[0] = "Z:\\nirgends\\a.wav".into();
    a[1] = "A".into();
    a[17] = "0".into();
    a[20] = "Texterin".into();
    a[21] = "ruhig".into();
    let mut b = a.clone();
    b[0] = "Z:\\nirgends\\b.wav".into();
    b[17] = "1".into();
    b[20] = String::new();
    b[21] = String::new();
    let lines = vec![
        "#-----SUMMARY-----#".to_owned(),
        "Name=Zwei".into(),
        "Shuffled=1".into(),
        "FremderSchluessel=x".into(),
        String::new(),
        "#-----SETTINGS-----#".into(),
        "Flags=1062".into(),
        String::new(),
        "#-----PREIMAGE-----#".into(),
        "0A1B2C3D|4E5F".into(),
        String::new(),
        "#-----CONTENT-----#".into(),
        "+Z:\\nirgends".into(),
        a.join("|"),
        "-Z:\\anderswo".into(),
        b.join("|"),
    ];
    let p = d.0.join("v02.aimppl4");
    std::fs::write(&p, utf16(&lines)).unwrap();
    let l = formats::read_list(&p, DEFAULT_FALLBACK).unwrap();
    assert_eq!(l.name.as_deref(), Some("Zwei"));
    assert_eq!(
        l.entries.len(),
        2,
        "PREIMAGE und Gruppenköpfe sind keine Einträge"
    );
    assert!(l.entries[0].disabled && !l.entries[1].disabled);
    assert_eq!(l.entries[0].lyricist.as_deref(), Some("Texterin"));
    assert_eq!(l.entries[0].mood.as_deref(), Some("ruhig"));
    assert_eq!(
        (l.entries[1].lyricist.as_ref(), l.entries[1].mood.as_ref()),
        (None, None)
    );
    assert_eq!(l.flags, Some(1062));
    assert!(l.shuffled);
    // kurze Zeile ohne Feld 18: aktiv
    let short = d.0.join("kurz.aimppl4");
    std::fs::write(&short, "#-----CONTENT-----#\nC:\\a.wav|T\n").unwrap();
    let l = formats::read_list(&short, DEFAULT_FALLBACK).unwrap();
    assert!(!l.entries[0].disabled);
}
