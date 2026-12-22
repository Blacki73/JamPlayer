//! Y3: Stream-Aufnahme gegen lokale Testserver (127.0.0.1) mit eigenen Daten – nie gegen echte
//! Dienste. Aufteilen bytegenau an den ICY-Metadaten, Tags, `.part`, Abbruch; Ogg und
//! Neukodieren nur, wenn `oggenc` bzw. `lame`/`flac` da sind.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use jam_audio::{OpenedStream, StreamOpener};
use jam_net::{Client, Radio, RadioSettings, RecordFormat, RecordOptions, RecordStatus};

const TIMEOUT: Duration = Duration::from_secs(20);

/// Testserver: je Verbindung ein Thread; `handler(verbindung)` antwortet.
fn server(handler: impl Fn(&mut TcpStream) + Send + Sync + 'static) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let handler = Arc::new(handler);
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let h = handler.clone();
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        break;
                    }
                    head.push(b[0]);
                }
                h(&mut s);
            });
        }
    });
    addr
}

/// ICY-Block mit Längenbyte.
fn block(text: &str) -> Vec<u8> {
    let n = text.len().div_ceil(16);
    let mut v = vec![n as u8];
    v.extend_from_slice(text.as_bytes());
    v.resize(1 + n * 16, 0);
    v
}

/// Nutzdaten mit Metadaten nach je `metaint` Bytes; `title(k)` für Block k.
fn interleave(audio: &[u8], metaint: usize, title: impl Fn(usize) -> Option<String>) -> Vec<u8> {
    let mut out = Vec::new();
    for (k, c) in audio.chunks(metaint).enumerate() {
        out.extend_from_slice(c);
        if c.len() == metaint {
            match title(k) {
                Some(t) => out.extend(block(&format!("StreamTitle='{t}';"))),
                None => out.push(0),
            }
        }
    }
    out
}

fn head(metaint: usize, ct: &str) -> String {
    format!(
        "ICY 200 OK\r\nicy-name: Eigener Testsender\r\nicy-br: 128\r\n\
         icy-metaint: {metaint}\r\ncontent-type: {ct}\r\n\r\n"
    )
}

/// Stille MPEG-1-Layer-III-Rahmen (128 kbit/s, 44,1 kHz, 417 Byte); die Nutzbytes zählen mit,
/// damit jede Stelle im Strom erkennbar ist.
fn mp3_frames(n: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for k in 0..n {
        let mut f = vec![0xFF, 0xFB, 0x90, 0x00];
        f.resize(417, 0);
        // Seiteninformation (32 Byte) bleibt null; dahinter ein Muster
        for (i, b) in f[36..].iter_mut().enumerate() {
            *b = ((k * 7 + i) % 251) as u8;
        }
        v.extend(f);
    }
    v
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jam-net-rec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Alle Dateien unter `d` (relativ, sortiert).
fn files(d: &Path) -> Vec<String> {
    let mut v = Vec::new();
    let mut stack = vec![d.to_path_buf()];
    while let Some(p) = stack.pop() {
        for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            } else {
                v.push(
                    e.path()
                        .strip_prefix(d)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    v.sort();
    v
}

fn radio() -> Radio {
    let r = Radio::new(Client::new());
    r.set_settings(RadioSettings {
        buffer_secs: 1,
        retries: 0,
        backoff: Duration::from_millis(20),
        max_kbps: None,
    });
    r
}

/// Liest den Strom im Hintergrund (wie der Dekoder), bis er endet.
fn drain(s: &mut OpenedStream) -> Arc<AtomicBool> {
    let mut reader = std::mem::replace(&mut s.reader, Box::new(std::io::empty()));
    let done = Arc::new(AtomicBool::new(false));
    let d2 = done.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while reader.read(&mut buf).unwrap_or(0) > 0 {}
        d2.store(true, Ordering::SeqCst);
    });
    done
}

fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < TIMEOUT, "Zeitüberschreitung: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_inactive(r: &Radio, tag: u64) -> RecordStatus {
    let mut last = None;
    wait("Aufnahme endet", || {
        last = r.recording(tag);
        last.as_ref()
            .is_some_and(|s| !s.active && s.converting == 0)
    });
    last.unwrap()
}

/// Inhalt ohne den ID3v2-Block am Anfang; dazu „Interpret - Titel“ aus dem Block.
fn strip_id3(data: &[u8]) -> (&[u8], Option<String>) {
    match jam_net::id3::tag_len(data) {
        Some(n) => (&data[n..], jam_net::id3::display(&data[..n])),
        None => (data, None),
    }
}

/// MP3-Strom mit Titelwechseln an den Metadatenblöcken 1, 3 und 5: jede Datei enthält genau
/// die Bytes zwischen zwei Wechseln; Tags (Titel, Interpret, Sender als Album, Adresse als
/// Kommentar); keine `.part` übrig; ein schon vorhandener Name wird nicht überschrieben;
/// Verbindungsende schließt die Aufnahme ab.
#[test]
fn icy_split_byte_exact_with_tags() {
    const MI: usize = 3000;
    let audio = mp3_frames(60); // 25 020 Byte
    let titles = |k: usize| match k {
        1 => Some("Band - Eins".to_owned()),
        3 => Some("Band - Zwei".to_owned()),
        5 => Some("Band - Drei".to_owned()),
        _ => None,
    };
    let body = interleave(&audio, MI, titles);
    let go = Arc::new(AtomicBool::new(false));
    let g2 = go.clone();
    let addr = server(move |s| {
        let _ = s.write_all(head(MI, "audio/mpeg").as_bytes());
        // erst senden, wenn die Aufnahme läuft (ein Teil liegt schon im Puffer)
        let _ = s.write_all(&body[..2000]);
        while !g2.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        for c in body[2000..].chunks(700) {
            if s.write_all(c).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    let d = dir("icy");
    // schon vorhanden: wird nicht überschrieben
    std::fs::create_dir_all(d.join("Eigener Testsender")).unwrap();
    std::fs::write(d.join("Eigener Testsender/Band - Zwei.mp3"), b"alt").unwrap();
    let r = radio();
    let mut s = r.open(&format!("http://{addr}/live"), 3).unwrap();
    wait("Daten im Puffer", || {
        r.status(3).is_some_and(|st| st.buffer_percent > 0)
    });
    r.start_recording(3, RecordOptions::new(d.clone())).unwrap();
    assert!(r.is_recording(3));
    go.store(true, Ordering::SeqCst);
    let _done = drain(&mut s);
    let st = wait_inactive(&r, 3);
    assert_eq!(st.error, None);
    assert_eq!(st.bytes, audio.len() as u64);
    assert_eq!(
        files(&d),
        [
            "Eigener Testsender/Band - Drei.mp3",
            "Eigener Testsender/Band - Eins.mp3",
            "Eigener Testsender/Band - Zwei (2).mp3",
            "Eigener Testsender/Band - Zwei.mp3",
            "Eigener Testsender/Unbekannt - Eigener Testsender.mp3",
        ]
    );
    let read = |n: &str| std::fs::read(d.join("Eigener Testsender").join(n)).unwrap();
    for (name, from, to, tag) in [
        (
            "Unbekannt - Eigener Testsender.mp3",
            0,
            2 * MI,
            "Eigener Testsender",
        ),
        ("Band - Eins.mp3", 2 * MI, 4 * MI, "Band - Eins"),
        ("Band - Zwei (2).mp3", 4 * MI, 6 * MI, "Band - Zwei"),
        ("Band - Drei.mp3", 6 * MI, audio.len(), "Band - Drei"),
    ] {
        let data = read(name);
        let (rest, shown) = strip_id3(&data);
        assert!(rest == &audio[from..to], "{name}: nicht bytegenau");
        assert_eq!(shown.as_deref(), Some(tag), "{name}");
    }
    assert_eq!(read("Band - Zwei.mp3"), b"alt");
    // Tags über jam-tags (lofty): Album = Sender, Kommentar = Adresse
    let info = jam_tags::fileinfo::read(&d.join("Eigener Testsender/Band - Eins.mp3")).unwrap();
    assert_eq!(info.tags.title, "Eins");
    assert_eq!(info.tags.artist, "Band");
    assert_eq!(info.tags.album, "Eigener Testsender");
    assert!(
        info.tags.comment.contains("/live"),
        "{:?}",
        info.tags.comment
    );
    assert_eq!(st.finished.len(), 4);
    let _ = std::fs::remove_dir_all(&d);
}

/// „Ersten, unvollständigen Titel verwerfen“ und Abbruch: die Aufnahme beginnt beim nächsten
/// Titelwechsel; Stoppen mitten im Titel schließt die Datei ab (keine `.part`), der Strom
/// läuft weiter; eine zweite Aufnahme danach legt neue Dateien an.
#[test]
fn discard_first_stop_and_restart() {
    const MI: usize = 2000;
    let audio = mp3_frames(200);
    let body = interleave(&audio, MI, |k| Some(format!("Gruppe - Lied {}", k / 4)));
    let addr = server(move |s| {
        let _ = s.write_all(head(MI, "audio/mpeg").as_bytes());
        // langsam: etwa 10 kB/s
        for c in body.chunks(400) {
            if s.write_all(c).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });
    let d = dir("discard");
    let r = radio();
    let mut s = r.open(&format!("http://{addr}/live"), 4).unwrap();
    // wie der Dekoder lesen, bis „Lied 0“ zu hören ist (nach Block 0), dann nicht mehr
    let mut buf = [0u8; 100];
    let t = Instant::now();
    while r.status(4).and_then(|st| st.stream_title).is_none() {
        assert!(s.reader.read(&mut buf).unwrap() > 0);
        assert!(t.elapsed() < TIMEOUT);
    }
    assert_eq!(
        r.status(4).unwrap().stream_title.as_deref(),
        Some("Gruppe - Lied 0")
    );
    let mut o = RecordOptions::new(d.clone());
    o.discard_first = true;
    o.station = Some("Mein Sender".into());
    r.start_recording(4, o).unwrap();
    // Der Puffer kann schon mehrere Titel enthalten (Aufnahme beginnt an der Hörposition):
    // erste Datei = „Lied 1“, genau ab seinem Wechsel (Block 4, nach 5 · MI Nutzbytes);
    // gestoppt wird mitten in einem Titel
    wait("Titel in Arbeit", || {
        r.recording(4).is_some_and(|st| st.file_bytes > 2000)
    });
    let st = r.recording(4).unwrap();
    let cur = st.file.clone().unwrap();
    assert!(PathBuf::from(format!("{}.part", cur.display())).exists());
    r.stop_recording(4);
    let st = r.recording(4).unwrap();
    assert!(!st.active);
    let f = files(&d);
    let last: usize = cur
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .rsplit(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let want: Vec<String> = (1..=last)
        .map(|k| format!("Mein Sender/Gruppe - Lied {k}.mp3"))
        .collect();
    assert_eq!(f, want);
    for k in 1..=last {
        let data = std::fs::read(d.join(format!("Mein Sender/Gruppe - Lied {k}.mp3"))).unwrap();
        let (rest, _) = strip_id3(&data);
        let from = (4 * k + 1) * MI;
        assert!(rest == &audio[from..from + rest.len()], "Lied {k}: Anfang");
        if k < last {
            assert_eq!(rest.len(), 4 * MI, "Lied {k} vollständig");
        } else {
            assert!(
                rest.len() < 4 * MI,
                "Lied {k} unvollständig: {}",
                rest.len()
            );
        }
    }
    // nochmal (ohne Verwerfen): der angefangene Titel ist eine eigene Datei
    let mut o = RecordOptions::new(d.clone());
    o.station = Some("Mein Sender".into());
    r.start_recording(4, o).unwrap();
    wait("zweite Aufnahme schreibt", || {
        r.recording(4).is_some_and(|st| st.bytes > 0)
    });
    r.stop_recording(4);
    let f2 = files(&d);
    // beginnt wieder an der Hörposition (mitten in „Lied 0“), nichts überschrieben
    assert!(f2.len() > f.len(), "{f2:?}");
    assert!(
        f2.contains(&"Mein Sender/Gruppe - Lied 0.mp3".to_owned()),
        "{f2:?}"
    );
    assert!(f.iter().all(|n| f2.contains(n)));
    assert!(f2.iter().all(|n| !n.ends_with(".part")), "{f2:?}");
    (s.close)();
    assert!(!r.is_recording(4));
    let _ = std::fs::remove_dir_all(&d);
}

/// WAV 8 kHz mono 16 bit mit Sinus.
fn wav(frames: usize, freq: f64) -> Vec<u8> {
    let data_len = (frames * 2) as u32;
    let mut v = Vec::new();
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&8000u32.to_le_bytes());
    v.extend_from_slice(&16000u32.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let s = ((2.0 * std::f64::consts::PI * freq * i as f64 / 8000.0).sin() * 9000.0) as i16;
        v.extend_from_slice(&s.to_le_bytes());
    }
    v
}

/// Datei mit einem externen Encoder; `None`, wenn er fehlt.
fn encode(tool: &str, d: &Path, ext: &str, frames: usize) -> Option<Vec<u8>> {
    let src = d.join("ton.wav");
    std::fs::write(&src, wav(frames, 440.0)).unwrap();
    let out = d.join(format!("ton.{ext}"));
    let st = match tool {
        "lame" => Command::new(tool)
            .arg("--quiet")
            .arg(&src)
            .arg(&out)
            .status(),
        _ => Command::new(tool)
            .args(["-Q", "-q", "4", "-o"])
            .arg(&out)
            .arg(&src)
            .status(),
    };
    if !st.is_ok_and(|s| s.success()) {
        eprintln!("{tool} fehlt – übersprungen");
        return None;
    }
    let v = std::fs::read(&out).unwrap();
    let _ = std::fs::remove_file(&src);
    let _ = std::fs::remove_file(&out);
    Some(v)
}

/// Dekodiert die Datei vollständig; liefert die Anzahl der Samples.
fn decode(p: &Path) -> usize {
    let (mut dec, _) = jam_audio::FileDecoder::open(p, jam_core::TrackId(0))
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let mut n = 0;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match dec.decode_next(&mut buf) {
            Ok(true) => n += buf.len(),
            Ok(false) => break,
            Err(e) => panic!("{}: {e}", p.display()),
        }
    }
    n
}

fn serve_whole(body: Vec<u8>, mi: usize, ct: &'static str) -> SocketAddr {
    server(move |s| {
        let _ = s.write_all(head(mi, ct).as_bytes());
        for c in body.chunks(1500) {
            if s.write_all(c).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    })
}

/// Ogg Vorbis: geteilt an Seitengrenzen, jede Datei beginnt mit den Kopfseiten, ist
/// vollständig dekodierbar und trägt Vorbis-Kommentare.
#[test]
fn ogg_split_files_decode_with_tags() {
    let d = dir("ogg");
    // 60 s: genug Seiten (je etwa 4 kB) für drei Teile
    let Some(ogg) = encode("oggenc", &d, "ogg", 480_000) else {
        return;
    };
    let mi = ogg.len() / 3 + 1;
    let body = interleave(&ogg, mi, |k| Some(format!("Ton - Teil {k}")));
    let addr = serve_whole(body, mi, "application/ogg");
    let r = radio();
    let mut s = r.open(&format!("http://{addr}/live"), 5).unwrap();
    r.start_recording(5, RecordOptions::new(d.clone())).unwrap();
    let _done = drain(&mut s);
    let st = wait_inactive(&r, 5);
    assert_eq!(st.error, None);
    let f = files(&d);
    assert_eq!(
        f,
        [
            "Eigener Testsender/Ton - Teil 0.ogg",
            "Eigener Testsender/Ton - Teil 1.ogg",
            "Eigener Testsender/Unbekannt - Eigener Testsender.ogg",
        ]
    );
    let mut total = 0;
    for n in &f {
        let p = d.join(n);
        let data = std::fs::read(&p).unwrap();
        assert!(data.starts_with(b"OggS"), "{n}");
        total += decode(&p);
    }
    // (fast) alles da: am Anfang jeder neuen Datei höchstens eine Seite doppelt bzw. fehlend
    assert!(total > 450_000, "{total} Samples");
    let info = jam_tags::fileinfo::read(&d.join("Eigener Testsender/Ton - Teil 1.ogg")).unwrap();
    assert_eq!(info.tags.title, "Teil 1");
    assert_eq!(info.tags.album, "Eigener Testsender");
    let _ = std::fs::remove_dir_all(&d);
}

/// Neu kodieren über den Konverter (X4): MP3-Strom (lame) → FLAC je Titel; die Rohdateien
/// verschwinden, die FLAC-Dateien sind dekodierbar und haben die Tags.
#[test]
fn convert_to_flac() {
    let d = dir("conv");
    let encoders = jam_convert::Encoders::detect();
    let flac = jam_convert::Format::Flac { level: 5 };
    if !encoders.available(flac) {
        eprintln!("flac fehlt – übersprungen");
        return;
    }
    let Some(mp3) = encode("lame", &d, "mp3", 80_000) else {
        return;
    };
    let mi = mp3.len() / 2 + 1;
    let body = interleave(&mp3, mi, |_| Some("Ton - Neu".to_owned()));
    let addr = serve_whole(body, mi, "audio/mpeg");
    let r = radio();
    let mut s = r.open(&format!("http://{addr}/live"), 6).unwrap();
    let mut o = RecordOptions::new(d.clone());
    o.format = RecordFormat::Convert(flac);
    o.encoders = encoders;
    o.template = "%Artist% - %Title%".into();
    r.start_recording(6, o).unwrap();
    let _done = drain(&mut s);
    let st = wait_inactive(&r, 6);
    assert_eq!(st.error, None);
    assert_eq!(
        files(&d),
        ["Ton - Neu.flac", "Unbekannt - Eigener Testsender.flac"]
    );
    let p = d.join("Ton - Neu.flac");
    assert!(decode(&p) > 1000);
    let info = jam_tags::fileinfo::read(&p).unwrap();
    assert_eq!(
        (info.tags.artist.as_str(), info.tags.title.as_str()),
        ("Ton", "Neu")
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// WAV- und FLAC-Sender (ohne Ogg) lassen sich nicht mitschneiden (Kopfdaten nur am Anfang);
/// ohne offenen Strom gibt es ebenfalls einen Fehler.
#[test]
fn wav_stream_and_unknown_tag_rejected() {
    let addr = serve_whole(wav(8000, 440.0), 1000, "audio/wav");
    let r = radio();
    let _s = r.open(&format!("http://{addr}/live"), 7).unwrap();
    let d = dir("wav");
    let e = r
        .start_recording(7, RecordOptions::new(d.clone()))
        .unwrap_err();
    assert!(e.contains("WAV"), "{e}");
    assert!(r
        .start_recording(99, RecordOptions::new(d.clone()))
        .is_err());
    assert!(!r.is_recording(7));
    assert!(files(&d).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}
