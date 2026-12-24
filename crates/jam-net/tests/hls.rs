//! Y2: HLS-Radio gegen einen lokalen Testserver (127.0.0.1) mit eigenen Segmenten: MPEG-TS
//! mit selbst gebauten (stillen) MP3-Rahmen, Live-Fortschreibung, Diskontinuität mit
//! Formatwechsel, Variantenauswahl, Titel aus `#EXTINF` und ID3; rohe MP3-Segmente mit
//! eigenem Testton (lame nötig). Y6: fMP4 mit AAC und AES-128-CBC mit selbst verschlüsselten
//! Segmenten (eigener Schlüssel und IV); SAMPLE-AES wird abgelehnt.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jam_audio::{render_until_finished, Player, StreamOpener};
use jam_core::{AudioSpec, PlaybackSettings, PlayerEvent, TrackSource};
use jam_net::{Client, Radio, RadioSettings};

type Handler = dyn Fn(&str, &mut TcpStream) + Send + Sync;

struct Server {
    addr: SocketAddr,
    hits: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(handler: impl Fn(&str, &mut TcpStream) + Send + Sync + 'static) -> Server {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let hits = Arc::new(Mutex::new(Vec::new()));
        let h2 = hits.clone();
        let handler: Arc<Handler> = Arc::new(handler);
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let handler = handler.clone();
                let hits = h2.clone();
                std::thread::spawn(move || {
                    let mut head = Vec::new();
                    let mut b = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") {
                        if s.read(&mut b).unwrap_or(0) == 0 {
                            return;
                        }
                        head.push(b[0]);
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    hits.lock().unwrap().push(path.clone());
                    handler(&path, &mut s);
                });
            }
        });
        Server { addr, hits }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }
}

fn reply(s: &mut TcpStream, ct: &str, body: &[u8]) {
    let _ = write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(body);
}

fn not_found(s: &mut TcpStream) {
    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
}

/// Stille MP3-Rahmen (Hauptdaten leer): MPEG-1 44,1 kHz mono 128 kbit/s (1152 Samples) bzw.
/// MPEG-2 22,05 kHz mono 80 kbit/s (576 Samples).
fn silent_mp3(frames: usize, mpeg2: bool) -> Vec<u8> {
    let (head, len) = if mpeg2 {
        ([0xFF, 0xF3, 0x90, 0xC0], 72 * 80_000 / 22_050)
    } else {
        ([0xFF, 0xFB, 0x90, 0xC0], 144 * 128_000 / 44_100)
    };
    let mut v = Vec::new();
    for _ in 0..frames {
        v.extend_from_slice(&head);
        v.resize(v.len() + len - 4, 0);
    }
    v
}

/// ID3v2.4 mit `TPE1`/`TIT2`.
fn id3(artist: &str, title: &str) -> Vec<u8> {
    let mut frames = Vec::new();
    for (id, v) in [(b"TPE1", artist), (b"TIT2", title)] {
        let size = v.len() + 1;
        frames.extend_from_slice(id);
        for k in [21, 14, 7, 0] {
            frames.push(((size >> k) & 0x7F) as u8);
        }
        frames.extend_from_slice(&[0, 0, 3]);
        frames.extend_from_slice(v.as_bytes());
    }
    let mut t = b"ID3\x04\x00\x00".to_vec();
    for k in [21, 14, 7, 0] {
        t.push(((frames.len() >> k) & 0x7F) as u8);
    }
    t.extend(frames);
    t
}

/// MPEG-TS: PAT, PMT (Audio-PID 0x101 MPEG-Audio, ID3-PID 0x102), PES-Pakete.
fn ts(audio: &[u8], meta: Option<&[u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cc = [0u8; 4];
    let mut packet = |out: &mut Vec<u8>, pid: u16, pusi: bool, data: &[u8], k: usize| {
        let mut p = vec![
            0x47,
            (if pusi { 0x40 } else { 0 }) | (pid >> 8) as u8,
            pid as u8,
        ];
        let room = 184;
        if data.len() >= room {
            p.push(0x10 | (cc[k] & 0x0F));
            p.extend_from_slice(&data[..room]);
        } else {
            p.push(0x30 | (cc[k] & 0x0F));
            let fill = room - data.len() - 1;
            p.push(fill as u8);
            if fill > 0 {
                p.push(0);
                p.extend(std::iter::repeat_n(0xFF, fill - 1));
            }
            p.extend_from_slice(data);
        }
        cc[k] = cc[k].wrapping_add(1);
        out.extend_from_slice(&p);
        room.min(data.len())
    };
    let pat = [
        0u8, 0x00, 0xB0, 13, 0, 1, 0xC1, 0, 0, 0, 1, 0xE1, 0x00, 0, 0, 0, 0,
    ];
    packet(&mut out, 0, true, &pat, 0);
    let pmt = [
        0u8, 0x02, 0xB0, 23, 0, 1, 0xC1, 0, 0, 0xE1, 0x01, 0xF0, 0, 0x03, 0xE1, 0x01, 0xF0, 0,
        0x15, 0xE1, 0x02, 0xF0, 0, 0, 0, 0, 0,
    ];
    packet(&mut out, 0x100, true, &pmt, 1);
    let pes = |id: u8, data: &[u8]| {
        let mut v = vec![0, 0, 1, id, 0, 0, 0x80, 0x80, 5, 0x21, 0, 1, 0, 1];
        v.extend_from_slice(data);
        v
    };
    let mut emit = |out: &mut Vec<u8>, pid: u16, d: Vec<u8>, k: usize| {
        let mut pos = 0;
        let mut first = true;
        while pos < d.len() {
            pos += packet(out, pid, first, &d[pos..], k);
            first = false;
        }
    };
    if let Some(m) = meta {
        emit(&mut out, 0x102, pes(0xBD, m), 3);
    }
    for chunk in audio.chunks(3000) {
        emit(&mut out, 0x101, pes(0xC0, chunk), 2);
    }
    out
}

fn settings(max_kbps: Option<u32>) -> RadioSettings {
    RadioSettings {
        buffer_secs: 1,
        retries: 2,
        backoff: Duration::from_millis(50),
        max_kbps,
    }
}

fn exact_player() -> (Player, jam_audio::OutputPipe) {
    let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
    p.set_playback(PlaybackSettings::EXACT);
    p.sync();
    (p, pipe)
}

/// Live-HLS: Master mit drei Varianten (Grenze 150 kbit/s → 128 000), Media-Playlist mit
/// Fenster von 4 Segmenten zu je 1 s, das jede Sekunde weiterwandert; ab Segment 4
/// Diskontinuität mit anderem Format (MPEG-2, 22,05 kHz). Titel aus `#EXTINF` und ID3.
#[test]
fn live_ts_variants_discontinuity_titles() {
    const SEGS: u64 = 8;
    let started: Arc<Mutex<Option<Instant>>> = Arc::default();
    let st2 = started.clone();
    let srv = Server::start(move |path, s| match path {
        "/master.m3u8" => reply(
            s,
            "application/vnd.apple.mpegurl",
            b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=64000\nlow.m3u8\n\
              #EXT-X-STREAM-INF:BANDWIDTH=256000,CODECS=\"mp4a.40.34\"\nhigh.m3u8\n\
              #EXT-X-STREAM-INF:BANDWIDTH=128000,CODECS=\"mp4a.40.34\"\nmid.m3u8\n",
        ),
        "/mid.m3u8" => {
            let t0 = *st2.lock().unwrap().get_or_insert_with(Instant::now);
            let avail = (3 + t0.elapsed().as_secs()).min(SEGS);
            let first = avail.saturating_sub(4);
            let mut p = format!(
                "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:{first}\n"
            );
            for k in first..avail {
                if k == 4 {
                    p.push_str("#EXT-X-DISCONTINUITY\n");
                }
                p.push_str(&format!("#EXTINF:1.0,Band - Teil {k}\nseg{k}.ts\n"));
            }
            if avail == SEGS {
                p.push_str("#EXT-X-ENDLIST\n");
            }
            reply(s, "application/vnd.apple.mpegurl", p.as_bytes());
        }
        _ => {
            let k: Option<u64> = path
                .strip_prefix("/seg")
                .and_then(|r| r.strip_suffix(".ts"))
                .and_then(|n| n.parse().ok());
            match k {
                Some(k) if k < SEGS => {
                    let mp3 = if k < 4 {
                        silent_mp3(38, false)
                    } else {
                        silent_mp3(38, true)
                    };
                    let meta = (k == 2).then(|| id3("Id3 Band", "Id3 Lied"));
                    reply(s, "video/mp2t", &ts(&mp3, meta.as_deref()));
                }
                _ => not_found(s),
            }
        }
    });
    let radio = Arc::new(Radio::new(Client::new()));
    radio.set_settings(settings(Some(150)));
    let (player, mut pipe) = exact_player();
    player.set_stream_opener(radio.clone());
    player.load([TrackSource {
        tag: 5,
        ..TrackSource::file(PathBuf::from(srv.url("/master.m3u8")))
    }]);
    player.play();
    let mut samples = 0usize;
    let mut titles: Vec<String> = Vec::new();
    let mut kbps = None;
    let ev = render_until_finished(&player, &mut pipe, Duration::from_secs(15), |b| {
        samples += b.len();
        if let Some(st) = radio.status(5) {
            kbps = st.bitrate_kbps;
            if let Some(t) = st.stream_title {
                if titles.last() != Some(&t) {
                    titles.push(t);
                }
            }
        }
    })
    .unwrap();
    assert!(
        !ev.iter()
            .any(|e| matches!(e, PlayerEvent::TrackError { .. })),
        "{ev:?}"
    );
    // 8 Segmente zu je 0,993 s bei 8 kHz
    let want = (8.0 * 38.0 * 1152.0 / 44_100.0 * 8000.0) as usize;
    assert!(
        samples > want * 9 / 10 && samples < want * 11 / 10,
        "{samples} statt ~{want}"
    );
    let hits = srv.hits.lock().unwrap().clone();
    assert!(hits.contains(&"/mid.m3u8".to_owned()), "{hits:?}");
    assert!(!hits.iter().any(|h| h == "/high.m3u8" || h == "/low.m3u8"));
    // jedes Segment genau einmal
    for k in 0..SEGS {
        let n = hits.iter().filter(|h| **h == format!("/seg{k}.ts")).count();
        assert_eq!(n, 1, "seg{k}: {hits:?}");
    }
    // mehrmals neu geladen (live)
    assert!(hits.iter().filter(|h| *h == "/mid.m3u8").count() >= 4);
    assert_eq!(kbps, Some(128));
    assert!(
        titles.contains(&"Id3 Band - Id3 Lied".to_owned()),
        "{titles:?}"
    );
    assert!(titles.contains(&"Band - Teil 7".to_owned()), "{titles:?}");
}

/// Rohe MP3-Segmente (je mit ID3-Kopf) aus einem eigenen Testton; VOD mit `#EXT-X-ENDLIST`.
#[test]
fn raw_mp3_segments_with_id3() {
    let dir = std::env::temp_dir().join(format!("jam-net-hls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("ton.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&wav, spec).unwrap();
    for i in 0..44_100 * 3 {
        let v = (2.0 * std::f64::consts::PI * 440.0 * f64::from(i) / 44_100.0).sin() * 12_000.0;
        w.write_sample(v as i16).unwrap();
    }
    w.finalize().unwrap();
    let mp3 = dir.join("ton.mp3");
    let ok = Command::new("lame")
        .args(["--quiet", "-t"])
        .arg(&wav)
        .arg(&mp3)
        .status();
    if !ok.is_ok_and(|s| s.success()) {
        eprintln!("lame fehlt – übersprungen");
        return;
    }
    let data = std::fs::read(&mp3).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let third = data.len() / 3;
    let parts: Vec<Vec<u8>> = (0..3)
        .map(|k| {
            let mut v = id3("Ton", &format!("Stück {k}"));
            let end = if k == 2 { data.len() } else { (k + 1) * third };
            v.extend_from_slice(&data[k * third..end]);
            v
        })
        .collect();
    let srv = Server::start(move |path, s| match path {
        "/radio.m3u8" => reply(
            s,
            "application/vnd.apple.mpegurl",
            b"#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXTINF:1,\na0.mp3\n#EXTINF:1,\na1.mp3\n\
              #EXTINF:1,\na2.mp3\n#EXT-X-ENDLIST\n",
        ),
        p => match p.strip_prefix("/a").and_then(|r| r.strip_suffix(".mp3")) {
            Some(n) => reply(s, "audio/mpeg", &parts[n.parse::<usize>().unwrap()]),
            None => not_found(s),
        },
    });
    let radio = Arc::new(Radio::new(Client::new()));
    radio.set_settings(settings(None));
    let (player, mut pipe) = exact_player();
    player.set_stream_opener(radio.clone());
    player.load([TrackSource {
        tag: 9,
        ..TrackSource::file(PathBuf::from(srv.url("/radio.m3u8")))
    }]);
    player.play();
    let mut out = Vec::new();
    let mut titles: Vec<String> = Vec::new();
    // erstes Erscheinen je Titels: zwischen Anfang und Ende des eben gespielten Blocks
    // (Ausgabe-Samples, 8000 Hz)
    let mut seen_at: Vec<(usize, usize)> = Vec::new();
    let ev = render_until_finished(&player, &mut pipe, Duration::from_secs(10), |b| {
        let before = out.len();
        out.extend_from_slice(b);
        // Offline läuft die Ausgabe schneller als Echtzeit: der Engine Zeit für ihren Takt
        // (≤ 5 ms) lassen, damit die Hörposition nachzieht
        std::thread::sleep(Duration::from_millis(10));
        if let Some(t) = radio.status(9).and_then(|s| s.stream_title) {
            if titles.last() != Some(&t) {
                titles.push(t);
                seen_at.push((before, out.len()));
            }
        }
    })
    .unwrap();
    assert!(
        !ev.iter()
            .any(|e| matches!(e, PlayerEvent::TrackError { .. })),
        "{ev:?}"
    );
    assert!(out.len() > 8000 * 5 / 2, "{}", out.len());
    let rms = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt();
    assert!(rms > 0.1, "{rms}");
    assert_eq!(titles.first().map(String::as_str), Some("Ton - Stück 0"));
    assert!(titles.contains(&"Ton - Stück 2".to_owned()), "{titles:?}");
    // BUG-045: Titel folgen dem hörbaren Abschnitt (Segmente zu je 1 s), nicht dem
    // gelesenen; Spielraum: Lesevorlauf des Dekoders (höchstens 4 KiB ≈ 0,25 s) und Takt
    assert_eq!(titles.len(), 3, "{titles:?} {seen_at:?}");
    for (k, &(from, to)) in seen_at.iter().enumerate().skip(1) {
        let (from, to) = (from as f64 / 8000.0, to as f64 / 8000.0);
        assert!(
            from <= k as f64 + 0.35 && to >= k as f64 - 0.35,
            "Titel {k} zwischen {from:.2} und {to:.2} s ({seen_at:?})"
        );
    }
}

fn encrypt(key: &[u8; 16], iv: &[u8; 16], data: &[u8]) -> Vec<u8> {
    use aes::cipher::{block_padding::Pkcs7, BlockModeEncrypt, KeyIvInit};
    let mut buf = vec![0u8; data.len() + 16];
    let n = cbc::Encryptor::<aes::Aes128>::new(key.into(), iv.into())
        .encrypt_padded_b2b::<Pkcs7>(data, &mut buf)
        .unwrap()
        .len();
    buf.truncate(n);
    buf
}

/// Y6 (Antworten 281/282): VOD aus fMP4-Segmenten mit AAC-LC, selbst mit AES-128-CBC
/// verschlüsselt (IV einmal aus dem Tag, sonst die Folgenummer); der ausgepackte Strom ist
/// genau die Folge der AAC-Rahmen mit ADTS-Köpfen. Schlüssel und Initialisierungsabschnitt
/// werden nur einmal geholt; SAMPLE-AES wird abgelehnt.
#[test]
fn encrypted_fmp4_aac_segments() {
    use jam_net::fmp4;
    const KEY: [u8; 16] = *b"eigener-schluess";
    const IV: [u8; 16] = [7; 16];
    let asc = [0x12u8, 0x08];
    let frames: Vec<Vec<Vec<u8>>> = (0..3u8)
        .map(|k| {
            (0..4u8)
                .map(|i| vec![k * 16 + i; 20 + usize::from(i)])
                .collect()
        })
        .collect();
    let segs: Vec<Vec<u8>> = frames
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let plain = fmp4::build::segment(1, k as u32, f);
            let iv = if k == 1 {
                IV
            } else {
                u128::from(10 + k as u64).to_be_bytes()
            };
            encrypt(&KEY, &iv, &plain)
        })
        .collect();
    let init = fmp4::build::init(1, &asc);
    let srv = Server::start(move |path, s| match path {
        "/enc.m3u8" => reply(
            s,
            "application/vnd.apple.mpegurl",
            b"#EXTM3U\n#EXT-X-VERSION:6\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:10\n\
              #EXT-X-MAP:URI=\"init.mp4\"\n#EXT-X-KEY:METHOD=AES-128,URI=\"/key\"\n\
              #EXTINF:1,A - Eins\ns0.m4s\n\
              #EXT-X-KEY:METHOD=AES-128,URI=\"/key\",IV=0x07070707070707070707070707070707\n\
              #EXTINF:1,\ns1.m4s\n#EXT-X-KEY:METHOD=AES-128,URI=\"/key\"\n\
              #EXTINF:1,A - Zwei\ns2.m4s\n#EXT-X-ENDLIST\n",
        ),
        "/sa.m3u8" => reply(
            s,
            "application/vnd.apple.mpegurl",
            b"#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-MAP:URI=\"init.mp4\"\n\
              #EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"/key\"\n#EXTINF:1,\ns0.m4s\n#EXT-X-ENDLIST\n",
        ),
        "/key" => reply(s, "application/octet-stream", &KEY),
        "/init.mp4" => reply(s, "video/mp4", &init),
        p => match p.strip_prefix("/s").and_then(|r| r.strip_suffix(".m4s")) {
            Some(n) => reply(s, "video/iso.segment", &segs[n.parse::<usize>().unwrap()]),
            None => not_found(s),
        },
    });
    let radio = Radio::new(Client::new());
    radio.set_settings(settings(None));
    let mut s = radio.open(&srv.url("/enc.m3u8"), 1).unwrap();
    let mut got = Vec::new();
    s.reader.read_to_end(&mut got).unwrap();
    let cfg = fmp4::parse_asc(&asc).unwrap();
    let mut want = Vec::new();
    for f in frames.iter().flatten() {
        want.extend_from_slice(&fmp4::adts_header(&cfg, f.len()));
        want.extend_from_slice(f);
    }
    assert!(
        got == want,
        "Strom weicht ab ({} statt {} Byte)",
        got.len(),
        want.len()
    );
    let hits = srv.hits.lock().unwrap().clone();
    assert_eq!(hits.iter().filter(|h| *h == "/key").count(), 1, "{hits:?}");
    assert_eq!(
        hits.iter().filter(|h| *h == "/init.mp4").count(),
        1,
        "{hits:?}"
    );
    let e = radio.open(&srv.url("/sa.m3u8"), 2).err().unwrap();
    assert!(
        e.contains("verschlüsselt") && e.contains("SAMPLE-AES"),
        "{e}"
    );
}

/// Y3: Aufnahme eines HLS-Senders (TS mit MP3): Rohdaten = ausgepackter Elementarstrom, eine
/// Datei je `#EXTINF`-Titel, genau an den Segmentgrenzen geteilt.
#[test]
fn recording_splits_at_segment_titles() {
    let seg = silent_mp3(10, false);
    let titles = ["A - Eins", "A - Eins", "A - Zwei", "A - Zwei", "A - Drei"];
    let srv = Server::start(move |path, s| match path {
        "/vod.m3u8" => {
            let mut p = "#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:0\n".to_owned();
            for (k, t) in titles.iter().enumerate() {
                p.push_str(&format!("#EXTINF:0.26,{t}\ns{k}.ts\n"));
            }
            p.push_str("#EXT-X-ENDLIST\n");
            reply(s, "application/vnd.apple.mpegurl", p.as_bytes());
        }
        _ if path.starts_with("/s") => reply(s, "video/mp2t", &ts(&silent_mp3(10, false), None)),
        _ => not_found(s),
    });
    let dir = std::env::temp_dir().join(format!("jam-net-hls-rec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let radio = Radio::new(Client::new());
    radio.set_settings(settings(None));
    let mut s = radio.open(&srv.url("/vod.m3u8"), 9).unwrap();
    let mut o = jam_net::RecordOptions::new(dir.clone());
    o.station = Some("HLS-Test".into());
    radio.start_recording(9, o).unwrap();
    let mut reader = std::mem::replace(&mut s.reader, Box::new(std::io::empty()));
    std::thread::spawn(move || {
        let mut b = [0u8; 4096];
        while reader.read(&mut b).unwrap_or(0) > 0 {}
    });
    let t = Instant::now();
    let st = loop {
        let st = radio.recording(9).unwrap();
        if !st.active {
            break st;
        }
        assert!(
            t.elapsed() < Duration::from_secs(20),
            "Aufnahme endet nicht"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(st.error, None);
    for (name, n) in [("Eins", 2), ("Zwei", 2), ("Drei", 1)] {
        let data = std::fs::read(dir.join(format!("HLS-Test/A - {name}.mp3"))).unwrap();
        let tag = jam_net::id3::tag_len(&data).unwrap();
        assert!(data[tag..] == seg.repeat(n), "{name}: nicht bytegenau");
    }
    assert_eq!(std::fs::read_dir(dir.join("HLS-Test")).unwrap().count(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}
