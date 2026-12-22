//! V2: Dateiinfo mit selbst erzeugten Dateien (`ui-fileinfo.md` v0.1, Testfälle 1–3): WAV
//! direkt geschrieben, MP3/FLAC daraus mit `lame` bzw. `flac` (siehe Containerfile; ohne
//! die Programme übersprungen).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use jam_tags::fileinfo::{self, Stamp, TagFields, WriteError};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-fileinfo-{tag}-{}", std::process::id()));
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

/// WAV 44,1 kHz, 16 Bit, Stereo, `secs` Sekunden (leiser Sinus).
fn wav(path: &Path, secs: u32) {
    let rate = 44_100u32;
    let frames = rate * secs;
    let data_len = frames * 4;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * 4).to_le_bytes());
    v.extend_from_slice(&4u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for k in 0..frames {
        let s = ((f64::from(k) * 0.05).sin() * 3000.0) as i16;
        v.extend_from_slice(&s.to_le_bytes());
        v.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, v).unwrap();
}

fn tool(name: &str, args: &[&str]) -> bool {
    match Command::new(name).args(args).output() {
        Ok(o) if o.status.success() => true,
        Ok(o) => panic!("{name}: {}", String::from_utf8_lossy(&o.stderr)),
        Err(_) => {
            eprintln!("{name} fehlt – übersprungen");
            false
        }
    }
}

/// Testfall 1 und 3 mit WAV: Qualität, Dauer, Schreiben (Haupttag und RIFF-INFO).
#[test]
fn wav_quality_duration_and_write() {
    let d = TempDir::new("wav");
    let p = d.0.join("ton.wav");
    wav(&p, 95);
    let info = fileinfo::read(&p).unwrap();
    assert_eq!(info.format.as_deref(), Some("WAVE (PCM)"));
    assert_eq!(
        fileinfo::quality_text(&info),
        "44100 Hz, 1411 kbps, 16 bit, Stereo"
    );
    assert_eq!(fileinfo::duration_text(info.duration.unwrap()), "1:35.000");
    assert_eq!(info.stamp.size, 44 + 95 * 176_400);
    assert!(info.writable);
    assert_eq!(info.tags, TagFields::default());
    assert_eq!(fileinfo::replay_gain_text(&info), "- / -");
    let fields = TagFields {
        title: "Neuer Titel".into(),
        artist: "Künstlerin".into(),
        year: "2026".into(),
        lyrics: "Zeile 1\nZeile 2".into(),
        ..TagFields::default()
    };
    let stamp = fileinfo::write_tags(&p, info.stamp, &fields).unwrap();
    let back = fileinfo::read(&p).unwrap();
    assert_eq!(back.stamp, stamp);
    assert_eq!(back.tags.title, "Neuer Titel");
    assert_eq!(back.tags.artist, "Künstlerin");
    assert_eq!(back.tags.year, "2026");
    assert_eq!(back.tags.lyrics, "Zeile 1\nZeile 2");
    // JamPlayer liest WAV-Titel aus RIFF-INFO
    let mut file = std::fs::File::open(&p).unwrap();
    let riff = jam_tags::BasicTags::from_riff_info(&jam_tags::read_riff_info(&mut file).unwrap());
    assert_eq!(riff.title.as_deref(), Some("Neuer Titel"));
    // Feld leeren entfernt es
    let cleared = TagFields {
        title: String::new(),
        ..back.tags.clone()
    };
    fileinfo::write_tags(&p, back.stamp, &cleared).unwrap();
    assert_eq!(fileinfo::read(&p).unwrap().tags.title, "");
}

/// Sicherheit: geänderte Datei (Größe/Zeit) wird nicht beschrieben.
#[test]
fn changed_file_is_not_written() {
    let d = TempDir::new("changed");
    let p = d.0.join("a.wav");
    wav(&p, 1);
    let info = fileinfo::read(&p).unwrap();
    // Datei verlängern (wie ein anderes Programm)
    let mut bytes = std::fs::read(&p).unwrap();
    bytes.extend_from_slice(&[0; 4]);
    std::fs::write(&p, &bytes).unwrap();
    let fields = TagFields {
        title: "X".into(),
        ..TagFields::default()
    };
    assert_eq!(
        fileinfo::write_tags(&p, info.stamp, &fields),
        Err(WriteError::Changed)
    );
    assert_eq!(std::fs::read(&p).unwrap(), bytes, "unverändert");
    // mit neuem Stand geht es
    let now = Stamp::of(&p).unwrap();
    assert!(fileinfo::write_tags(&p, now, &fields).is_ok());
}

/// Unbekanntes Format: nur lesbar, Größe und Zeit trotzdem da.
#[test]
fn unknown_format_is_read_only() {
    let d = TempDir::new("unknown");
    let p = d.0.join("x.bin");
    std::fs::write(&p, b"kein Audio").unwrap();
    let info = fileinfo::read(&p).unwrap();
    assert!(!info.writable);
    assert_eq!(info.format, None);
    assert_eq!(info.stamp.size, 10);
    let r = fileinfo::write_tags(&p, info.stamp, &TagFields::default());
    assert!(matches!(r, Err(WriteError::Failed(_))), "{r:?}");
}

/// Testfall 3 mit MP3 und FLAC (aus WAV erzeugt); FLAC mit eingebettetem PNG-Cover über
/// `metaflac`.
#[test]
fn mp3_and_flac_roundtrip() {
    let d = TempDir::new("enc");
    let w = d.0.join("q.wav");
    wav(&w, 3);
    let mp3 = d.0.join("q.mp3");
    let flac = d.0.join("q.flac");
    let ws = w.to_str().unwrap();
    if !tool("lame", &["--quiet", "-b", "128", ws, mp3.to_str().unwrap()])
        || !tool("flac", &["-s", "-f", "-o", flac.to_str().unwrap(), ws])
    {
        return;
    }
    let m = fileinfo::read(&mp3).unwrap();
    assert_eq!(m.format.as_deref(), Some("MP3"));
    assert_eq!(m.sample_rate, Some(44_100));
    assert!(m.bitrate.is_some_and(|b| (120..=136).contains(&b)), "{m:?}");
    assert!(m.duration.unwrap() >= Duration::from_millis(2900));
    let f = fileinfo::read(&flac).unwrap();
    assert_eq!(f.format.as_deref(), Some("FLAC"));
    assert_eq!(f.bit_depth, Some(16));
    assert_eq!(f.duration, Some(Duration::from_secs(3)));
    for (p, info) in [(&mp3, m), (&flac, f)] {
        assert!(info.writable, "{p:?}");
        let fields = TagFields {
            title: "Titel ÄÖÜ".into(),
            album: "Album".into(),
            track: "7".into(),
            comment: "Kommentar".into(),
            ..TagFields::default()
        };
        fileinfo::write_tags(p, info.stamp, &fields).unwrap();
        let back = fileinfo::read(p).unwrap();
        assert_eq!(back.tags.title, "Titel ÄÖÜ", "{p:?}");
        assert_eq!(back.tags.album, "Album");
        assert_eq!(back.tags.track, "7");
        assert_eq!(back.tags.comment, "Kommentar");
    }
    // Cover und ReplayGain (metaflac, falls vorhanden)
    let png = d.0.join("c.png");
    std::fs::write(&png, tiny_png()).unwrap();
    if tool(
        "metaflac",
        &[
            &format!("--import-picture-from={}", png.display()),
            "--set-tag=REPLAYGAIN_TRACK_GAIN=-6.5 dB",
            flac.to_str().unwrap(),
        ],
    ) {
        let f = fileinfo::read(&flac).unwrap();
        let c = f.cover.clone().expect("Cover");
        assert_eq!(c.data, tiny_png());
        assert_eq!(fileinfo::replay_gain_text(&f), "−6,50 dB / -");
    }
}

/// Kleinstes PNG (1×1, rot), von Hand zusammengesetzt.
fn tiny_png() -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn adler(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + u32::from(x)) % 65521;
            b = (b + a) % 65521;
        }
        b << 16 | a
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&1u32.to_be_bytes());
    ihdr.extend_from_slice(&1u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    let raw = [0u8, 255, 0, 0];
    // zlib, unkomprimierter Block
    let mut z = vec![0x78, 0x01, 1, 4, 0, 0xFB, 0xFF];
    z.extend_from_slice(&raw);
    z.extend_from_slice(&adler(&raw).to_be_bytes());
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

/// W1: Bewertung in MP3 (`POPM`) und FLAC (`FMPS_RATING`) schreiben, lesen und entfernen;
/// WAV ist nicht vorgesehen, eine geänderte Datei wird nicht beschrieben.
#[test]
fn rating_roundtrip() {
    use jam_tags::rating::{read_rating, write_rating};
    let d = TempDir::new("rating");
    let w = d.0.join("r.wav");
    wav(&w, 1);
    assert_eq!(write_rating(&w, None, 3), Err(WriteError::ReadOnly));
    let mp3 = d.0.join("r.mp3");
    let flac = d.0.join("r.flac");
    let ws = w.to_str().unwrap();
    if !tool("lame", &["--quiet", "-b", "128", ws, mp3.to_str().unwrap()])
        || !tool("flac", &["-s", "-f", "-o", flac.to_str().unwrap(), ws])
    {
        return;
    }
    for p in [&mp3, &flac] {
        assert_eq!(read_rating(p), None, "{p:?}");
        let st = write_rating(p, Some(Stamp::of(p).unwrap()), 4).unwrap();
        assert_eq!(read_rating(p), Some(4), "{p:?}");
        // Tags und Dauer bleiben lesbar
        let info = fileinfo::read(p).unwrap();
        assert!(
            info.duration.unwrap() >= Duration::from_millis(900),
            "{p:?}"
        );
        write_rating(p, Some(st), 1).unwrap();
        assert_eq!(read_rating(p), Some(1));
        write_rating(p, None, 0).unwrap();
        assert_eq!(read_rating(p), None, "{p:?}");
        let old = Stamp {
            size: 1,
            modified: None,
        };
        assert_eq!(write_rating(p, Some(old), 2), Err(WriteError::Changed));
    }
}
