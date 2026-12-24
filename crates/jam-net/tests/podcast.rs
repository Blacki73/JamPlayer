//! Y5: Podcasts gegen einen lokalen Testserver (127.0.0.1) mit eigenen Feeds und eigenen
//! kurzen Folgen (WAV im Code, MP3 über `lame`, falls vorhanden) – nie gegen echte Dienste.

use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jam_audio::{render_until_finished, Player, SeekSource};
use jam_core::{AudioSpec, PlaybackSettings, PlayerEvent, TrackSource};
use jam_net::httpseek::HttpSeek;
use jam_net::podcast::{self, Fetched, Library, Status};
use jam_net::{Client, Radio};

/// Eine Anfrage, wie der Server sie sah.
#[derive(Debug, Clone)]
struct Hit {
    path: String,
    head: String,
}

type Handler = dyn Fn(&Hit, &mut TcpStream) + Send + Sync;

struct Server {
    addr: SocketAddr,
    hits: Arc<Mutex<Vec<Hit>>>,
}

impl Server {
    fn start(handler: impl Fn(&Hit, &mut TcpStream) + Send + Sync + 'static) -> Server {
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
                    let hit = Hit {
                        path: head.split_whitespace().nth(1).unwrap_or("/").to_owned(),
                        head,
                    };
                    hits.lock().unwrap().push(hit.clone());
                    handler(&hit, &mut s);
                });
            }
        });
        Server { addr, hits }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    fn hits(&self, path: &str) -> Vec<Hit> {
        self.hits
            .lock()
            .unwrap()
            .iter()
            .filter(|h| h.path == path)
            .cloned()
            .collect()
    }
}

fn header<'a>(h: &'a Hit, name: &str) -> Option<&'a str> {
    h.head.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

/// Datei mit Bereichen ausliefern (206 bei `Range: bytes=N-`), optional langsam.
fn serve_file(h: &Hit, s: &mut TcpStream, data: &[u8], ranges: bool, ct: &str, delay: u64) {
    let start = header(h, "range").filter(|_| ranges).and_then(|r| {
        r.strip_prefix("bytes=")?
            .split('-')
            .next()?
            .parse::<usize>()
            .ok()
    });
    let head = match start {
        Some(a) if a >= data.len() => {
            let _ = write!(s, "HTTP/1.0 416 Range Not Satisfiable\r\n\r\n");
            return;
        }
        Some(a) => format!(
            "HTTP/1.0 206 Partial Content\r\nContent-Type: {ct}\r\nAccept-Ranges: bytes\r\n\
             Content-Range: bytes {a}-{}/{}\r\nContent-Length: {}\r\n\r\n",
            data.len() - 1,
            data.len(),
            data.len() - a
        ),
        None => format!(
            "HTTP/1.0 200 OK\r\nContent-Type: {ct}\r\n{}Content-Length: {}\r\n\r\n",
            if ranges {
                "Accept-Ranges: bytes\r\n"
            } else {
                ""
            },
            data.len()
        ),
    };
    if s.write_all(head.as_bytes()).is_err() {
        return;
    }
    for c in data[start.unwrap_or(0)..].chunks(8192) {
        if s.write_all(c).is_err() {
            return;
        }
        if delay > 0 {
            std::thread::sleep(Duration::from_millis(delay));
        }
    }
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

/// Kurze MP3-Folge über `lame` (`None`, wenn `lame` fehlt).
fn mp3(tag: &str, secs: usize) -> Option<Vec<u8>> {
    let dir = std::env::temp_dir().join(format!("jam-pod-mp3-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    let w = dir.join("in.wav");
    std::fs::write(&w, wav(8000 * secs, 330.0).0).ok()?;
    let m = dir.join("out.mp3");
    let ok = Command::new("lame")
        .args(["--quiet", "-b", "32"])
        .arg(&w)
        .arg(&m)
        .status()
        .ok()?
        .success();
    let data = ok.then(|| std::fs::read(&m).ok()).flatten();
    let _ = std::fs::remove_dir_all(&dir);
    data
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jam-podit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn feed_xml(items: &[(&str, &str)]) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\"?><rss version=\"2.0\" \
         xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\"><channel>\
         <title>Attrappen-Podcast</title><itunes:image href=\"/bild.png\"/>",
    );
    for (guid, file) in items {
        s.push_str(&format!(
            "<item><title>Folge {guid}</title><guid>{guid}</guid>\
             <pubDate>Tue, 01 Dec 2026 10:00:00 +0000</pubDate>\
             <enclosure url=\"{file}\" type=\"audio/mpeg\"/><itunes:duration>4</itunes:duration>\
             </item>"
        ));
    }
    s.push_str("</channel></rss>");
    s
}

/// Abruf mit ETag und Last-Modified (304), neue Folge zählt; Fehler bleiben am Abo.
#[test]
fn fetch_with_etag_and_merge() {
    let feed = Arc::new(Mutex::new(feed_xml(&[("1", "ep1.mp3")])));
    let f2 = feed.clone();
    let srv = Server::start(move |h, s| {
        if h.path != "/feed.xml" {
            let _ = write!(s, "HTTP/1.0 404 Not Found\r\n\r\n");
            return;
        }
        let body = f2.lock().unwrap().clone();
        let etag = format!("\"v{}\"", body.len());
        if header(h, "if-none-match") == Some(etag.as_str()) {
            let _ = write!(s, "HTTP/1.0 304 Not Modified\r\nETag: {etag}\r\n\r\n");
            return;
        }
        let _ = write!(
            s,
            "HTTP/1.0 200 OK\r\nContent-Type: application/rss+xml\r\nETag: {etag}\r\n\
             Last-Modified: Tue, 01 Dec 2026 10:00:00 GMT\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
    });
    let c = Client::new();
    let mut lib = Library::load(Some(tmp("etag")));
    let url = srv.url("/feed.xml");
    assert!(lib.subscribe(&url, ""));
    let Fetched::Feed {
        feed: f,
        etag,
        last_modified,
    } = podcast::fetch(&c, &url, "", "").unwrap()
    else {
        panic!("kein Feed");
    };
    assert_eq!(f.episodes[0].url, srv.url("/ep1.mp3"));
    assert_eq!(f.image, srv.url("/bild.png"));
    assert_eq!(lib.subs[0].merge(&f, 1).len(), 1);
    lib.subs[0].etag = etag.clone();
    lib.subs[0].last_modified = last_modified.clone();
    // unverändert
    assert!(matches!(
        podcast::fetch(&c, &url, &etag, &last_modified).unwrap(),
        Fetched::NotModified
    ));
    let h = srv.hits("/feed.xml");
    let last = h.last().unwrap();
    assert_eq!(header(last, "if-none-match"), Some(etag.as_str()));
    assert_eq!(
        header(last, "if-modified-since"),
        Some("Tue, 01 Dec 2026 10:00:00 GMT")
    );
    // neue Folge
    *feed.lock().unwrap() = feed_xml(&[("2", "ep2.mp3"), ("1", "ep1.mp3")]);
    let Fetched::Feed { feed: f, .. } = podcast::fetch(&c, &url, &etag, &last_modified).unwrap()
    else {
        panic!("kein neuer Feed");
    };
    assert_eq!(lib.subs[0].merge(&f, 2), vec!["2".to_owned()]);
    assert_eq!(lib.subs[0].title, "Attrappen-Podcast");
    assert_eq!(lib.subs[0].new_count(), 2);
    // Fehler: 404 bzw. kein Feed
    assert!(podcast::fetch(&c, &srv.url("/fehlt.xml"), "", "").is_err());
}

/// Herunterladen über `.part`, Fortschritt, Abbruch (löscht `.part`), Fortsetzen einer
/// vorhandenen `.part`-Datei mit Range.
#[test]
fn download_progress_cancel_and_resume() {
    let data: Arc<Vec<u8>> = Arc::new((0..200_000u32).map(|i| (i % 251) as u8).collect());
    let d2 = data.clone();
    let srv = Server::start(move |h, s| {
        let slow = h.path == "/langsam.mp3";
        serve_file(h, s, &d2, true, "audio/mpeg", if slow { 30 } else { 0 });
    });
    let c = Client::new();
    let dir = tmp("dl");
    let dest = dir.join("Abo").join("folge.mp3");
    // Abbruch nach dem ersten Fortschritt
    let cancel = AtomicBool::new(false);
    let mut seen = Vec::new();
    let r = podcast::download(
        &c,
        &srv.url("/langsam.mp3"),
        &dest,
        &mut |n, t| {
            seen.push((n, t));
            if n > 0 {
                cancel.store(true, Ordering::Relaxed);
            }
        },
        &cancel,
    );
    assert_eq!(r, Err("abgebrochen".to_owned()));
    assert!(!dest.exists());
    assert!(!podcast::part_path(&dest).exists(), ".part gelöscht");
    assert_eq!(seen[0], (0, Some(200_000)));
    // vorhandene .part-Datei: fortgesetzt
    std::fs::write(podcast::part_path(&dest), &data[..50_000]).unwrap();
    let cancel = AtomicBool::new(false);
    let mut last = (0, None);
    podcast::download(
        &c,
        &srv.url("/schnell.mp3"),
        &dest,
        &mut |n, t| last = (n, t),
        &cancel,
    )
    .unwrap();
    assert_eq!(last, (200_000, Some(200_000)));
    assert_eq!(std::fs::read(&dest).unwrap(), *data);
    assert!(!podcast::part_path(&dest).exists());
    let h = srv.hits("/schnell.mp3");
    assert_eq!(header(&h[0], "range"), Some("bytes=50000-"));
}

/// Spulbare HTTP-Quelle: Range-Anfragen, kurze Sprünge ohne neue Verbindung, Server ohne
/// Bereiche.
#[test]
fn http_seek_ranges() {
    let data: Arc<Vec<u8>> = Arc::new((0..600_000u32).map(|i| (i % 253) as u8).collect());
    let d2 = data.clone();
    let srv = Server::start(move |h, s| {
        serve_file(
            h,
            s,
            &d2,
            h.path == "/mit.bin",
            "application/octet-stream",
            0,
        );
    });
    let mut src = HttpSeek::open(Client::new(), &srv.url("/mit.bin")).unwrap();
    assert_eq!(src.byte_len(), Some(600_000));
    assert!(src.ranges);
    let mut b = [0u8; 10];
    src.read_exact(&mut b).unwrap();
    assert_eq!(b, data[..10]);
    // kurzer Sprung nach vorn: weitergelesen
    src.seek(SeekFrom::Start(1000)).unwrap();
    src.read_exact(&mut b).unwrap();
    assert_eq!(b, data[1000..1010]);
    assert_eq!(src.requests, 1);
    // zurück und weit nach vorn: Range
    src.seek(SeekFrom::Start(5)).unwrap();
    src.read_exact(&mut b).unwrap();
    assert_eq!(b, data[5..15]);
    src.seek(SeekFrom::End(-10)).unwrap();
    let mut rest = Vec::new();
    src.read_to_end(&mut rest).unwrap();
    assert_eq!(rest, data[599_990..]);
    assert_eq!(src.requests, 3);
    let ranges: Vec<String> = srv
        .hits("/mit.bin")
        .iter()
        .filter_map(|h| header(h, "range").map(str::to_owned))
        .collect();
    assert_eq!(ranges, ["bytes=5-", "bytes=599990-"]);
    // ohne Bereiche: von vorn lesen und überspringen
    let mut src = HttpSeek::open(Client::new(), &srv.url("/ohne.bin")).unwrap();
    assert!(!src.ranges);
    src.seek(SeekFrom::Start(90_000)).unwrap();
    src.read_exact(&mut b).unwrap();
    assert_eq!(b, data[90_000..90_010]);
    src.seek(SeekFrom::Start(3)).unwrap();
    src.read_exact(&mut b).unwrap();
    assert_eq!(b, data[3..13]);
}

/// Engine: Folge über HTTP mit Länge; Spulen (auch schon während des Verbindens, wie beim
/// Fortsetzen) über Range-Anfragen; Ausgabe bitgleich ab der Zielstelle.
#[test]
fn engine_streams_episode_with_range_seek() {
    let (file, samples) = wav(8000 * 40, 440.0);
    let file = Arc::new(file);
    let f2 = file.clone();
    let srv = Server::start(move |h, s| serve_file(h, s, &f2, true, "audio/wav", 0));
    let radio = Arc::new(Radio::new(Client::new()));
    let (player, mut pipe) = Player::offline(AudioSpec::new(8000, 1));
    player.set_playback(PlaybackSettings::EXACT);
    player.sync();
    player.set_stream_opener(radio);
    player.load([TrackSource {
        tag: 3,
        ..TrackSource::file(PathBuf::from(srv.url("/folge.wav")))
    }]);
    player.play();
    // gleich nach dem Start (Strom noch im Aufbau): auf 36 s
    player.seek(Duration::from_secs(36));
    let mut out = Vec::new();
    let events = render_until_finished(&player, &mut pipe, Duration::from_secs(10), |b| {
        out.extend_from_slice(b)
    })
    .unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, PlayerEvent::TrackStarted(i)
            if i.duration == Some(Duration::from_secs(40)) && i.tag == 3)),
        "{events:?}"
    );
    assert!(!events
        .iter()
        .any(|e| matches!(e, PlayerEvent::TrackError { .. })));
    assert_eq!(out.len(), 8000 * 4, "nur die letzten 4 s");
    assert!(out == samples[8000 * 36..], "nicht bitgleich ab 36 s");
    assert!(srv
        .hits("/folge.wav")
        .iter()
        .any(|h| header(h, "range").is_some()));
}

/// MP3-Folge (lame) über die Engine: Länge bekannt, Spulen während der Wiedergabe.
#[test]
fn engine_streams_mp3_episode_and_seeks() {
    let Some(data) = mp3("eng", 8) else {
        eprintln!("lame fehlt: übersprungen");
        return;
    };
    let data = Arc::new(data);
    let d2 = data.clone();
    let srv = Server::start(move |h, s| serve_file(h, s, &d2, true, "audio/mpeg", 0));
    let radio = Arc::new(Radio::new(Client::new()));
    let (player, mut pipe) = Player::offline(AudioSpec::new(8000, 1));
    player.set_stream_opener(radio);
    player.load([TrackSource::file(PathBuf::from(srv.url("/folge.mp3")))]);
    player.play();
    let mut frames = 0usize;
    let mut seeked = false;
    let mut positions = Vec::new();
    let events = render_until_finished(&player, &mut pipe, Duration::from_secs(20), |b| {
        frames += b.len();
        // nach 1 s auf 6 s springen
        if !seeked && frames >= 8000 {
            seeked = true;
            player.seek(Duration::from_secs(6));
        }
    })
    .unwrap();
    for e in &events {
        if let PlayerEvent::Position { position, .. } = e {
            positions.push(*position);
        }
    }
    let dur = events.iter().find_map(|e| match e {
        PlayerEvent::TrackStarted(i) => i.duration,
        _ => None,
    });
    assert!(
        dur.is_some_and(|d| d.as_secs_f64() > 7.5 && d.as_secs_f64() < 8.5),
        "{dur:?}"
    );
    assert!(
        positions.iter().any(|p| p.as_secs_f64() >= 6.0),
        "{positions:?}"
    );
    // gespult: deutlich weniger als 8 s ausgegeben
    assert!(frames < 8000 * 5, "{frames}");
    assert!(!events
        .iter()
        .any(|e| matches!(e, PlayerEvent::TrackError { .. })));
    let _ = Status::New;
}

/// F6c: Podcast-Suche gegen eine Attrappe der iTunes Search API: Abfrage, Zwischenspeicher,
/// Drosselung.
#[test]
fn itunes_search_mock() {
    use jam_net::podcast::search::{ItunesSearch, PodcastSource, Throttle};
    let srv = Server::start(move |h, s| {
        let term = h
            .path
            .split('&')
            .find_map(|p| p.strip_prefix("term="))
            .unwrap_or("")
            .to_owned();
        let body = format!(
            "{{\"resultCount\":1,\"results\":[{{\"collectionName\":\"Treffer {term}\",\
             \"artistName\":\"Autor\",\"primaryGenreName\":\"Technik\",\
             \"feedUrl\":\"http://127.0.0.1:9/{term}.xml\",\
             \"artworkUrl100\":\"http://127.0.0.1:9/{term}.jpg\",\
             \"collectionViewUrl\":\"http://127.0.0.1:9/{term}\"}}]}}"
        );
        let _ = write!(
            s,
            "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
    });
    let src = ItunesSearch::with_base(Client::new(), &srv.url("/search"));
    assert_eq!(src.name(), "Apple Podcasts");
    let h = src.search("rust", 10, "de").unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].title, "Treffer rust");
    assert_eq!(h[0].feed_url, "http://127.0.0.1:9/rust.xml");
    let all: Vec<String> = srv
        .hits
        .lock()
        .unwrap()
        .iter()
        .map(|h| h.path.clone())
        .collect();
    assert_eq!(
        all,
        ["/search?media=podcast&entity=podcast&term=rust&limit=10&country=DE"]
    );
    // gleiche Anfrage: Zwischenspeicher
    assert_eq!(src.search("rust", 10, "DE").unwrap(), h);
    assert_eq!(srv.hits.lock().unwrap().len(), 1);
    // Drosselung: 2 je 400 ms – die dritte wartet
    src.set_throttle(Throttle::new(2, Duration::from_millis(400)));
    let t = std::time::Instant::now();
    for term in ["a", "b", "c"] {
        assert_eq!(
            src.search(term, 5, "DE").unwrap()[0].title,
            format!("Treffer {term}")
        );
    }
    assert!(
        t.elapsed() >= Duration::from_millis(350),
        "{:?}",
        t.elapsed()
    );
    assert_eq!(srv.hits.lock().unwrap().len(), 4);
    assert!(src.search("  ", 5, "DE").unwrap().is_empty());
}
