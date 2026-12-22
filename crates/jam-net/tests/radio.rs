//! Y1: Internetradio gegen lokale Testserver (127.0.0.1) mit eigenen Daten – nie gegen echte
//! Dienste. Formate MP3/Ogg/FLAC nur, wenn `lame`/`oggenc`/`flac` da sind.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jam_audio::{render_until_finished, Player, StreamOpener};
use jam_core::{AudioSpec, PlaybackSettings, PlayerEvent, TrackSource};
use jam_net::{Client, HttpError, LinkState, Radio, RadioSettings};

type Handler = dyn Fn(&str, usize, &mut TcpStream) + Send + Sync;

/// Testserver: je Verbindung ein Thread; `handler(pfad, nr, verbindung)` antwortet.
struct Server {
    addr: SocketAddr,
    hits: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(handler: impl Fn(&str, usize, &mut TcpStream) + Send + Sync + 'static) -> Server {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let hits = Arc::new(Mutex::new(Vec::new()));
        let h2 = hits.clone();
        let handler: Arc<Handler> = Arc::new(handler);
        let count = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let handler = handler.clone();
                let hits = h2.clone();
                let n = count.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(move || {
                    let head = read_head(&mut s);
                    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    assert!(head.contains("Icy-MetaData: 1") || !path.starts_with("/live"));
                    hits.lock().unwrap().push(path.clone());
                    handler(&path, n, &mut s);
                });
            }
        });
        Server { addr, hits }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }
}

fn read_head(s: &mut impl Read) -> String {
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if s.read(&mut b).unwrap_or(0) == 0 {
            break;
        }
        head.push(b[0]);
    }
    String::from_utf8_lossy(&head).into_owned()
}

/// Daten in Stücken schreiben (Metadaten über Paketgrenzen); Fehler (Leser weg) beenden.
fn send(s: &mut impl Write, data: &[u8], piece: usize) {
    for c in data.chunks(piece) {
        if s.write_all(c).is_err() {
            return;
        }
        let _ = s.flush();
    }
}

/// ICY-Block mit Längenbyte.
fn block(text: &str) -> Vec<u8> {
    let n = text.len().div_ceil(16);
    let mut v = vec![n as u8];
    v.extend_from_slice(text.as_bytes());
    v.resize(1 + n * 16, 0);
    v
}

/// Nutzdaten mit Metadaten nach je `metaint` Bytes; `title(k)` für Block k (`None` = leer).
fn interleave(audio: &[u8], metaint: usize, title: impl Fn(usize) -> Option<String>) -> Vec<u8> {
    let mut out = Vec::new();
    for (k, c) in audio.chunks(metaint).enumerate() {
        out.extend_from_slice(c);
        if c.len() == metaint {
            match title(k) {
                Some(t) => out.extend(block(&format!("StreamTitle='{t}';StreamUrl='';"))),
                None => out.push(0),
            }
        }
    }
    out
}

/// WAV 8 kHz mono 16 bit mit Sinus; liefert (Datei, Samples als f32).
fn wav(frames: usize, freq: f64) -> (Vec<u8>, Vec<f32>) {
    let samples: Vec<i16> = (0..frames)
        .map(|i| ((2.0 * std::f64::consts::PI * freq * i as f64 / 8000.0).sin() * 9000.0) as i16)
        .collect();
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
    for s in &samples {
        v.extend_from_slice(&s.to_le_bytes());
    }
    let f = samples.iter().map(|&s| f32::from(s) / 32768.0).collect();
    (v, f)
}

fn icy_head(metaint: usize, ct: &str) -> String {
    format!(
        "ICY 200 OK\r\nicy-name: Eigener Testsender\r\nicy-genre: Testtöne\r\nicy-br: 128\r\n\
         icy-metaint: {metaint}\r\ncontent-type: {ct}\r\n\r\n"
    )
}

fn fast(retries: u32) -> RadioSettings {
    RadioSettings {
        buffer_secs: 1,
        retries,
        backoff: Duration::from_millis(20),
        max_kbps: None,
    }
}

fn exact_player() -> (Player, jam_audio::OutputPipe) {
    let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
    p.set_playback(PlaybackSettings::EXACT);
    p.sync();
    (p, pipe)
}

/// Strom über die Engine ohne Signalformung: bitgleich zur Quelle, Titel aus ICY, kein Spulen.
#[test]
fn engine_plays_icy_wav_bit_exact() {
    let (file, samples) = wav(80_000, 440.0);
    let body = interleave(&file, 1000, |k| Some(format!("Interpret {k} - Titel {k}")));
    let srv = Server::start(move |_, _, s| {
        let _ = s.write_all(icy_head(1000, "audio/wav").as_bytes());
        send(s, &body, 333);
    });
    let radio = Arc::new(Radio::new(Client::new()));
    radio.set_settings(fast(0));
    let (player, mut pipe) = exact_player();
    player.set_stream_opener(radio.clone());
    player.load([TrackSource {
        tag: 7,
        ..TrackSource::file(PathBuf::from(srv.url("/live")))
    }]);
    player.play();
    player.seek(Duration::from_millis(500));
    let mut out = Vec::new();
    let mut titles = Vec::new();
    let events = render_until_finished(&player, &mut pipe, Duration::from_secs(10), |b| {
        out.extend_from_slice(b);
        if let Some(st) = radio.status(7) {
            if let Some(t) = st.stream_title {
                if titles.last() != Some(&t) {
                    titles.push(t);
                }
            }
        }
    })
    .unwrap();
    assert!(events
        .iter()
        .any(|e| matches!(e, PlayerEvent::TrackStarted(i) if i.duration.is_none() && i.tag == 7)));
    assert!(!events
        .iter()
        .any(|e| matches!(e, PlayerEvent::TrackError { .. })));
    assert_eq!(out.len(), samples.len());
    assert!(out == samples, "nicht bitgleich");
    // Titel folgen der Lese-Position des Dekoders (nicht dem Netzthread): mehrere, aufsteigend
    let nums: Vec<usize> = titles
        .iter()
        .map(|t| t.split_whitespace().nth(1).unwrap().parse().unwrap())
        .collect();
    assert!(nums.len() >= 3, "{titles:?}");
    assert!(nums.windows(2).all(|w| w[0] < w[1]), "{titles:?}");
}

/// Status: Sender, Genre, Bitrate, Titel getrennt; Füllstand.
#[test]
fn status_from_headers_and_metadata() {
    let audio = vec![0x55u8; 20_000];
    let body = interleave(&audio, 500, |k| {
        (k == 0).then(|| "Gruppe Ä - Lied - Teil 2".to_owned())
    });
    let srv = Server::start(move |_, _, s| {
        let _ = s.write_all(icy_head(500, "audio/mpeg").as_bytes());
        send(s, &body, 4096);
    });
    let radio = Radio::new(Client::new());
    radio.set_settings(fast(0));
    let mut st = radio.open(&srv.url("/live"), 3).unwrap();
    assert_eq!(st.ext.as_deref(), Some("mp3"));
    let mut got = Vec::new();
    st.reader.read_to_end(&mut got).unwrap();
    assert_eq!(got, audio);
    let s = radio.status(3).unwrap();
    assert_eq!(s.station.as_deref(), Some("Eigener Testsender"));
    assert_eq!(s.genre.as_deref(), Some("Testtöne"));
    assert_eq!(s.bitrate_kbps, Some(128));
    assert_eq!(s.artist.as_deref(), Some("Gruppe Ä"));
    assert_eq!(s.title.as_deref(), Some("Lied - Teil 2"));
    assert_eq!(s.title_changes, 1);
    assert_eq!(s.state, LinkState::Ended);
    (st.close)();
    assert!(radio.status(3).is_none());
}

/// Abbruch: neu verbinden mit Backoff, danach höchstens `retries` Fehlversuche, dann Ende.
#[test]
fn reconnects_after_drop_then_gives_up() {
    let audio: Vec<u8> = (0..30_000u32).map(|i| (i % 251) as u8).collect();
    let (a, b) = audio.split_at(12_000);
    let (a, b) = (a.to_vec(), b.to_vec());
    let srv = Server::start(move |_, n, s| match n {
        0 => {
            let _ = s.write_all(icy_head(0, "audio/mpeg").as_bytes());
            send(s, &a, 1000);
        }
        1 => {
            let _ = s.write_all(icy_head(0, "audio/mpeg").as_bytes());
            send(s, &b, 1000);
        }
        _ => {
            let _ = s.write_all(b"HTTP/1.0 503 Service Unavailable\r\n\r\n");
        }
    });
    let radio = Radio::new(Client::new());
    radio.set_settings(fast(3));
    let t = Instant::now();
    let mut st = radio.open(&srv.url("/live"), 1).unwrap();
    let mut got = Vec::new();
    // Y2 (Antwort 275): an der Grenze zum neuen Teilstrom einmal Ende, dann weiter
    st.reader.read_to_end(&mut got).unwrap();
    assert_eq!(got.len(), 12_000);
    assert!((st.restart.as_ref().unwrap())());
    st.reader.read_to_end(&mut got).unwrap();
    assert!(!(st.restart.as_ref().unwrap())());
    assert_eq!(got, audio);
    let s = radio.status(1).unwrap();
    assert_eq!(s.reconnects, 1);
    assert_eq!(s.state, LinkState::Ended);
    // 1 + 1 + 3 Verbindungen; Backoff 20 + 20 + 40 + 80 ms
    assert_eq!(srv.hits.lock().unwrap().len(), 5);
    assert!(t.elapsed() >= Duration::from_millis(150));
}

/// Höchstens fünf Weiterleitungen (auch relative), die sechste ist ein Fehler.
#[test]
fn redirects_up_to_five() {
    let srv = Server::start(|path, _, s| {
        if path == "/nf" {
            let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            return;
        }
        let k: usize = path.trim_start_matches("/r/").parse().unwrap_or(99);
        let _ = if k < 10 {
            write!(
                s,
                "HTTP/1.1 302 Found\r\nLocation: {}\r\nContent-Length: 0\r\n\r\n",
                if k.is_multiple_of(2) {
                    format!("/r/{}", k + 1)
                } else {
                    format!("{}", k + 1)
                }
            )
        } else {
            write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
        };
    });
    let c = Client::new();
    let r = c.get(&srv.url("/r/5"), &[]).unwrap();
    assert_eq!(r.url.path, "/r/10");
    assert_eq!(r.read_body(100).unwrap(), b"ok");
    assert!(matches!(
        c.get(&srv.url("/r/4"), &[]),
        Err(HttpError::TooManyRedirects)
    ));
    match c.get(&srv.url("/nf"), &[]) {
        Err(HttpError::Status(404, r)) => assert_eq!(r, "Not Found"),
        Err(e) => panic!("{e}"),
        Ok(_) => panic!("404 nicht erkannt"),
    }
}

/// Radio-Link auf eine PLS, die auf eine M3U zeigt: der erste nicht erreichbare Eintrag wird
/// übersprungen, der Strom aus der M3U geöffnet.
#[test]
fn resolves_pls_and_m3u() {
    let srv_addr = Arc::new(Mutex::new(String::new()));
    let a2 = srv_addr.clone();
    let srv = Server::start(move |path, _, s| {
        let base = a2.lock().unwrap().clone();
        let _ = match path {
            "/sender.pls" => write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: audio/x-scpls\r\n\r\n[playlist]\r\n\
                 NumberOfEntries=2\r\nFile1={base}/fehlt\r\nTitle1=weg\r\n\
                 File2={base}/weiter.m3u\r\nVersion=2\r\n"
            ),
            "/weiter.m3u" => write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\n#EXTM3U\n\
                 #EXTINF:-1,Sender\n{base}/live\n"
            ),
            "/live" => {
                let _ = s.write_all(icy_head(0, "audio/mpeg").as_bytes());
                s.write_all(b"AUDIODATEN")
            }
            _ => write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"),
        };
    });
    *srv_addr.lock().unwrap() = format!("http://{}", srv.addr);
    let radio = Radio::new(Client::new());
    radio.set_settings(fast(0));
    let mut st = radio.open(&srv.url("/sender.pls"), 2).unwrap();
    let mut got = Vec::new();
    st.reader.read_to_end(&mut got).unwrap();
    assert_eq!(got, b"AUDIODATEN");
    assert!(radio.status(2).unwrap().url.ends_with("/live"));
    assert_eq!(
        *srv.hits.lock().unwrap(),
        ["/sender.pls", "/fehlt", "/weiter.m3u", "/live"]
    );
    // Playlist ohne erreichbare Adresse: Fehler
    assert!(radio.open(&srv.url("/fehlt.pls"), 9).is_err());
}

/// HTTPS mit eigenem Zertifikat (nur dem Test bekannt); ohne passende Wurzel scheitert TLS.
#[test]
fn https_with_own_certificate() {
    use rustls::pki_types::PrivateKeyDer;
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = ck.cert.der().clone();
    let key = PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = Arc::new(
        rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.clone()], key)
            .unwrap(),
    );
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(tcp) = s else { continue };
            let cfg = cfg.clone();
            std::thread::spawn(move || {
                let conn = rustls::ServerConnection::new(cfg).unwrap();
                let mut tls = rustls::StreamOwned::new(conn, tcp);
                let head = read_head(&mut tls);
                if head.is_empty() {
                    return;
                }
                let _ = tls.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 5\r\n\r\nhallo",
                );
                tls.conn.send_close_notify();
                let _ = tls.flush();
            });
        }
    });
    let url = format!("https://localhost:{port}/x");
    let r = Client::with_roots(vec![cert]).get(&url, &[]).unwrap();
    assert_eq!(r.read_body(100).unwrap(), b"hallo");
    match Client::with_roots(vec![]).get(&url, &[]) {
        Err(HttpError::Tls(_)) | Err(HttpError::Io(_)) => {}
        Err(e) => panic!("unerwartet: {e}"),
        Ok(_) => panic!("ohne Wurzelzertifikat verbunden"),
    }
}

/// Eigene Testtöne als MP3/Ogg/FLAC kodiert und als Strom abgespielt (Encoder nötig).
#[test]
fn engine_plays_encoded_streams() {
    let dir = std::env::temp_dir().join(format!("jam-net-fmt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("ton.wav");
    std::fs::write(&src, wav(16_000, 523.0).0).unwrap();
    let encoders: [(&str, &str, &str, Vec<String>); 4] = [
        ("lame", "mp3", "audio/mpeg", vec!["--quiet".into()]),
        (
            "oggenc",
            "ogg",
            "application/ogg",
            vec!["-Q".into(), "-o".into()],
        ),
        (
            "flac",
            "flac",
            "audio/flac",
            vec!["-s".into(), "-f".into(), "-o".into()],
        ),
        (
            "flac",
            "oga",
            "audio/ogg",
            vec!["-s".into(), "-f".into(), "--ogg".into(), "-o".into()],
        ),
    ];
    for (tool, ext, ct, args) in encoders {
        let out = dir.join(format!("ton.{ext}"));
        let ok = if tool == "lame" {
            Command::new(tool).args(&args).arg(&src).arg(&out).status()
        } else {
            Command::new(tool).args(&args).arg(&out).arg(&src).status()
        };
        if !ok.is_ok_and(|s| s.success()) {
            eprintln!("{tool} fehlt – {ext} übersprungen");
            continue;
        }
        let rms = play_file(&out, ct);
        assert!(rms > 0.05, "{ext}: zu leise ({rms})");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn play_file(path: &Path, ct: &'static str) -> f32 {
    let body = interleave(&std::fs::read(path).unwrap(), 2048, |k| {
        Some(format!("Ton - Stück {k}"))
    });
    let srv = Server::start(move |_, _, s| {
        let _ = s.write_all(icy_head(2048, ct).as_bytes());
        send(s, &body, 1500);
    });
    let radio = Arc::new(Radio::new(Client::new()));
    radio.set_settings(fast(0));
    let (player, mut pipe) = exact_player();
    player.set_stream_opener(radio);
    player.load([PathBuf::from(srv.url("/live"))]);
    player.play();
    let mut out = Vec::new();
    let ev = render_until_finished(&player, &mut pipe, Duration::from_secs(10), |b| {
        out.extend_from_slice(b)
    })
    .unwrap();
    assert!(
        !ev.iter()
            .any(|e| matches!(e, PlayerEvent::TrackError { .. })),
        "{}: {ev:?}",
        path.display()
    );
    assert!(
        out.len() > 8000,
        "{}: {} Samples",
        path.display(),
        out.len()
    );
    (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt()
}

/// Y2 (Antwort 273): Verbinden blockiert die Engine nicht – Befehle gehen sofort durch,
/// Stopp bricht den Aufbau ab (kein Titelstart danach).
#[test]
fn connecting_does_not_block_engine() {
    let (file, _) = wav(8000, 440.0);
    let srv = Server::start(move |_, _, s| {
        std::thread::sleep(Duration::from_millis(1500));
        let _ = s.write_all(icy_head(0, "audio/wav").as_bytes());
        send(s, &file, 4096);
    });
    let radio = Arc::new(Radio::new(Client::new()));
    radio.set_settings(fast(0));
    let (player, _pipe) = exact_player();
    player.set_stream_opener(radio);
    player.load([PathBuf::from(srv.url("/live"))]);
    player.play();
    let t = Instant::now();
    player.sync();
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "{:?}",
        t.elapsed()
    );
    player.stop();
    player.sync();
    assert!(
        t.elapsed() < Duration::from_millis(800),
        "{:?}",
        t.elapsed()
    );
    std::thread::sleep(Duration::from_millis(2000));
    let events: Vec<_> = player.events().try_iter().collect();
    assert!(
        !events.iter().any(|e| matches!(
            e,
            PlayerEvent::TrackStarted(_) | PlayerEvent::TrackError { .. }
        )),
        "{events:?}"
    );
}

/// Y2 (Antwort 275): Ogg Vorbis bricht mitten im Strom ab, der neue Strom beginnt mit eigenen
/// Kopfdaten – der Dekoder fängt neu an, kein Fehler, beide Teile hörbar (oggenc nötig).
#[test]
fn ogg_continues_after_reconnect() {
    let dir = std::env::temp_dir().join(format!("jam-net-ogg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("ton.wav");
    std::fs::write(&src, wav(80_000, 523.0).0).unwrap();
    let out = dir.join("ton.ogg");
    let ok = Command::new("oggenc")
        .args(["-Q", "-q", "8", "-o"])
        .arg(&out)
        .arg(&src)
        .status();
    if !ok.is_ok_and(|s| s.success()) {
        eprintln!("oggenc fehlt – übersprungen");
        return;
    }
    let ogg = std::fs::read(&out).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    // Kopfdaten (Codebücher) sind bei 8 kHz mono ein großer Teil der Datei: bei 80 % abbrechen
    let half = ogg[..ogg.len() * 4 / 5].to_vec();
    let srv = Server::start(move |_, n, s| match n {
        0 => {
            let _ = s.write_all(icy_head(0, "application/ogg").as_bytes());
            send(s, &half, 1000);
        }
        1 => {
            let _ = s.write_all(icy_head(0, "application/ogg").as_bytes());
            send(s, &ogg, 1000);
        }
        _ => {
            let _ = s.write_all(b"HTTP/1.0 503 Service Unavailable\r\n\r\n");
        }
    });
    let radio = Arc::new(Radio::new(Client::new()));
    radio.set_settings(fast(1));
    let (player, mut pipe) = exact_player();
    player.set_stream_opener(radio);
    player.load([PathBuf::from(srv.url("/live"))]);
    player.play();
    let mut samples = 0usize;
    let ev = render_until_finished(&player, &mut pipe, Duration::from_secs(10), |b| {
        samples += b.len()
    })
    .unwrap();
    assert!(
        !ev.iter()
            .any(|e| matches!(e, PlayerEvent::TrackError { .. })),
        "{ev:?}"
    );
    // erster Teil (abgebrochen) plus ganzer zweiter Strom
    assert!(samples > 80_000 + 10_000, "{samples}");
}
