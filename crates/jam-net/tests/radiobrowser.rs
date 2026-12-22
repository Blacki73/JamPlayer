//! Radio-Browser (Y3b) gegen eigene Attrappen auf 127.0.0.1: nie gegen den echten Dienst.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jam_net::radiobrowser::{CategoryKind, Discovery, Query, RadioBrowser, Top, PAGE};
use jam_net::{Client, LogoCache};

type Handler = dyn Fn(&str) -> (u16, Vec<u8>) + Send + Sync;

/// Eigener HTTP-Server; merkt sich Pfad und User-Agent jeder Anfrage.
struct Mock {
    base: String,
    log: Arc<Mutex<Vec<(String, String)>>>,
}

impl Mock {
    fn start(h: impl Fn(&str) -> (u16, Vec<u8>) + Send + Sync + 'static) -> Mock {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let h: Arc<Handler> = Arc::new(h);
        let lg = log.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let (h, lg) = (h.clone(), lg.clone());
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
                    let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
                    let ua = head
                        .lines()
                        .find_map(|l| l.strip_prefix("User-Agent: "))
                        .unwrap_or("")
                        .to_owned();
                    lg.lock().unwrap().push((path.clone(), ua));
                    let (status, body) = h(&path);
                    let _ = write!(
                        s,
                        "HTTP/1.0 {status} X\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    let _ = s.write_all(&body);
                });
            }
        });
        Mock {
            base: format!("http://127.0.0.1:{port}"),
            log,
        }
    }

    fn paths(&self) -> Vec<String> {
        self.log
            .lock()
            .unwrap()
            .iter()
            .map(|(p, _)| p.clone())
            .collect()
    }
}

/// Eigener Sender Nr. `k` als JSON.
fn station(k: u32) -> String {
    format!(
        r#"{{"stationuuid":"uuid-{k}","name":"Testsender {k}","url":"http://127.0.0.1:9/s{k}.pls",
        "url_resolved":"http://127.0.0.1:9/s{k}","codec":"MP3","bitrate":{},"hls":0,
        "favicon":"","tags":"eigen,test","countrycode":"DE","language":"deutsch",
        "votes":{k},"clickcount":{},"lastcheckok":1}}"#,
        64 + k,
        1000 - k
    )
}

/// `offset`/`limit` aus der Abfrage.
fn param(path: &str, key: &str) -> Option<String> {
    let q = path.split_once('?')?.1;
    q.split('&')
        .find_map(|kv| kv.strip_prefix(&format!("{key}=")).map(str::to_owned))
}

/// 120 Sender, seitenweise.
fn api(path: &str) -> (u16, Vec<u8>) {
    let p = path.split('?').next().unwrap_or("");
    let page = |path: &str| {
        let off: u32 = param(path, "offset")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let lim: u32 = param(path, "limit")
            .and_then(|v| v.parse().ok())
            .unwrap_or(100);
        let list: Vec<String> = (off..(off + lim).min(120)).map(station).collect();
        format!("[{}]", list.join(","))
    };
    let body = match p {
        "/json/stations/search" | "/json/stations/topclick" | "/json/stations/topvote" => {
            page(path)
        }
        "/json/stations/byuuid" => {
            let u = param(path, "uuids").unwrap_or_default();
            let list: Vec<String> = u
                .split(',')
                .filter_map(|u| u.strip_prefix("uuid-")?.parse().ok())
                .map(station)
                .collect();
            format!("[{}]", list.join(","))
        }
        "/json/tags" | "/json/tags/ro" => {
            r#"[{"name":"rock","stationcount":"5"},{"name":"pop","stationcount":"12"},
               {"name":"","stationcount":"99"}]"#
                .into()
        }
        "/json/countries" => r#"[{"name":"Germany","iso_3166_1":"DE","stationcount":7}]"#.into(),
        "/json/languages" => r#"[{"name":"german","iso_639":null,"stationcount":3}]"#.into(),
        _ if p.starts_with("/json/url/") => format!(
            r#"{{"ok":"true","message":"retrieved station url","stationuuid":"{}","name":"x","url":"y"}}"#,
            &p[10..]
        ),
        _ => return (404, b"nicht da".to_vec()),
    };
    (200, body.into_bytes())
}

fn browser(servers: Vec<String>) -> RadioBrowser {
    RadioBrowser::new(Client::new(), Discovery::Fixed(servers))
}

#[test]
fn search_paging_filters_and_user_agent() {
    let m = Mock::start(api);
    let rb = browser(vec![m.base.clone()]);
    let mut q = Query {
        name: "Test Sender".into(),
        tag: "eigen".into(),
        countrycode: "DE".into(),
        language: "deutsch".into(),
        codec: "MP3".into(),
        ..Query::default()
    };
    let first = rb.search(&q).unwrap();
    assert_eq!(first.len(), PAGE as usize);
    let s = &first[1];
    assert_eq!(s.stationuuid, "uuid-1");
    assert_eq!(s.name, "Testsender 1");
    assert_eq!(s.play_url(), "http://127.0.0.1:9/s1");
    assert_eq!((s.codec.as_str(), s.bitrate), ("MP3", 65));
    assert_eq!(s.tag_list(), ["eigen", "test"]);
    assert_eq!((s.votes, s.clickcount, s.lastcheckok), (1, 999, true));
    // „Mehr laden“: nächste Seiten bis zum Ende
    q.offset = 50;
    assert_eq!(rb.search(&q).unwrap()[0].stationuuid, "uuid-50");
    q.offset = 100;
    assert_eq!(rb.search(&q).unwrap().len(), 20);
    let log = m.log.lock().unwrap().clone();
    let (path, ua) = &log[0];
    for part in [
        "name=Test%20Sender",
        "tag=eigen",
        "tagExact=true",
        "countrycode=DE",
        "language=deutsch",
        "codec=MP3",
        "order=clickcount",
        "reverse=true",
        "offset=0",
        "limit=50",
        "hidebroken=true",
    ] {
        assert!(path.contains(part), "{part} fehlt in {path}");
    }
    assert_eq!(ua, &format!("JamPlayer/{}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn top_lists_categories_uuids_and_clicks() {
    let m = Mock::start(api);
    let rb = browser(vec![m.base.clone()]);
    let top = rb.top(Top::Click, 50, 10).unwrap();
    assert_eq!(top.len(), 10);
    assert_eq!(top[0].stationuuid, "uuid-50");
    assert_eq!(rb.top(Top::Vote, 0, 5).unwrap().len(), 5);
    let tags = rb.categories(CategoryKind::Tags, "", 100).unwrap();
    let names: Vec<_> = tags
        .iter()
        .map(|c| (c.name.as_str(), c.stationcount))
        .collect();
    assert_eq!(names, [("pop", 12), ("rock", 5)]);
    assert_eq!(
        rb.categories(CategoryKind::Tags, "ro", 100).unwrap().len(),
        2
    );
    let c = rb.categories(CategoryKind::Countries, "", 100).unwrap();
    assert_eq!((c[0].name.as_str(), c[0].code.as_str()), ("Germany", "DE"));
    let l = rb.categories(CategoryKind::Languages, "", 100).unwrap();
    assert_eq!((l[0].name.as_str(), l[0].code.as_str()), ("german", ""));
    let favs = rb.by_uuid(&["uuid-3".into(), "uuid-7".into()]).unwrap();
    assert_eq!(favs.len(), 2);
    assert_eq!(favs[1].name, "Testsender 7");
    assert!(rb.count_click("uuid-3").unwrap());
    let paths = m.paths();
    assert!(paths.contains(&"/json/stations/topclick?offset=50&limit=10&hidebroken=true".into()));
    assert!(paths
        .iter()
        .any(|p| p.starts_with("/json/stations/topvote?offset=0&limit=5")));
    assert!(paths
        .contains(&"/json/tags?order=stationcount&reverse=true&hidebroken=true&limit=100".into()));
    assert!(paths.iter().any(|p| p.starts_with("/json/tags/ro?")));
    assert!(paths.contains(&"/json/stations/byuuid?uuids=uuid-3,uuid-7".into()));
    assert!(paths.contains(&"/json/url/uuid-3".into()));
}

#[test]
fn failing_server_switches_to_next() {
    let bad = Mock::start(|_| (500, b"kaputt".to_vec()));
    // geschlossener Port: Verbindung abgelehnt
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let good = Mock::start(api);
    let rb = browser(vec![closed, bad.base.clone(), good.base.clone()]);
    let r = rb.search(&Query::default()).unwrap();
    assert_eq!(r.len(), PAGE as usize);
    assert_eq!(rb.current_server().as_deref(), Some(good.base.as_str()));
    // danach gleich beim funktionierenden Server
    rb.top(Top::Vote, 0, 3).unwrap();
    assert_eq!(bad.paths().len(), 1);
    assert_eq!(good.paths().len(), 2);
    // alle ausgefallen: klare Meldung
    let none = browser(vec![bad.base.clone()]);
    let e = none.search(&Query::default()).unwrap_err();
    assert!(e.to_string().contains("keine Verbindung"), "{e}");
}

/// Serverwahl über DNS: `localhost` auflösen, rückwärts über einen eigenen Namensserver.
#[test]
fn dns_discovery_and_servers_fallback() {
    let m = Mock::start(|p| {
        if p == "/json/servers" {
            (200, br#"[{"ip":"127.0.0.1","name":"localhost"}]"#.to_vec())
        } else {
            api(p)
        }
    });
    let port = m.base.rsplit(':').next().unwrap().to_owned();
    let ns = |names: &'static [&'static str]| -> SocketAddr {
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let a = s.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut b = [0u8; 512];
            while let Ok((n, from)) = s.recv_from(&mut b) {
                let _ = s.send_to(&jam_net::dns::ptr_answer(&b[..n], names), from);
            }
        });
        a
    };
    let disc = |names| Discovery::Dns {
        name: "localhost".into(),
        nameservers: Some(vec![ns(names)]),
        base: format!("http://{{}}:{port}"),
    };
    let rb = RadioBrowser::new(Client::new(), disc(&["LOCALHOST", "localhost"]));
    assert_eq!(rb.servers().unwrap(), [format!("http://localhost:{port}")]);
    assert_eq!(rb.top(Top::Click, 0, 2).unwrap().len(), 2);
    assert!(!m.paths().contains(&"/json/servers".to_owned()));
    // kein PTR-Name: Liste über /json/servers
    let rb = RadioBrowser::new(Client::new(), disc(&[]));
    assert_eq!(rb.servers().unwrap(), [format!("http://localhost:{port}")]);
    assert!(m.paths().contains(&"/json/servers".to_owned()));
    // Liste gilt für die Sitzung
    let n = m.paths().len();
    rb.servers().unwrap();
    assert_eq!(m.paths().len(), n);
}

/// Y6 (Antwort 299): Der SRV-Eintrag `_api._tcp.<Name>` ist die erste Quelle der Serverwahl;
/// ohne SRV-Sätze gilt die Rückwärtsauflösung.
#[test]
fn dns_discovery_prefers_srv() {
    let m = Mock::start(api);
    let port = m.base.rsplit(':').next().unwrap().to_owned();
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u16>::new()));
    let ns = |recs: &'static [(u16, u16, u16, &'static str)]| -> SocketAddr {
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let a = s.local_addr().unwrap();
        let asked = asked.clone();
        std::thread::spawn(move || {
            let mut b = [0u8; 512];
            while let Ok((n, from)) = s.recv_from(&mut b) {
                let q = &b[..n];
                let typ = u16::from_be_bytes([q[n - 4], q[n - 3]]);
                asked.lock().unwrap().push(typ);
                let reply = if typ == jam_net::dns::TYPE_SRV {
                    jam_net::dns::srv_answer(q, recs)
                } else {
                    jam_net::dns::ptr_answer(q, &["localhost"])
                };
                let _ = s.send_to(&reply, from);
            }
        });
        a
    };
    let disc = |recs| Discovery::Dns {
        name: "localhost".into(),
        nameservers: Some(vec![ns(recs)]),
        base: format!("http://{{}}:{port}"),
    };
    // SRV mit zwei Zielen: beide in der Liste, keine PTR-Anfrage
    let rb = RadioBrowser::new(
        Client::new(),
        disc(&[(10, 1, 443, "Localhost"), (10, 1, 443, "127.0.0.1")]),
    );
    let mut s = rb.servers().unwrap();
    s.sort();
    assert_eq!(
        s,
        [
            format!("http://127.0.0.1:{port}"),
            format!("http://localhost:{port}")
        ]
    );
    assert_eq!(rb.top(Top::Click, 0, 2).unwrap().len(), 2);
    assert_eq!(*asked.lock().unwrap(), [jam_net::dns::TYPE_SRV]);
    // ohne SRV-Sätze: Rückwärtsauflösung wie bisher
    asked.lock().unwrap().clear();
    let rb = RadioBrowser::new(Client::new(), disc(&[]));
    assert_eq!(rb.servers().unwrap(), [format!("http://localhost:{port}")]);
    let a = asked.lock().unwrap().clone();
    assert_eq!(a[0], jam_net::dns::TYPE_SRV);
    assert!(a.contains(&jam_net::dns::TYPE_PTR), "{a:?}");
}

/// Kleines PNG (1×1).
fn png() -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend_from_slice(&[0u8; 100]);
    v
}

#[test]
fn logo_cache_fetch_reject_and_limit() {
    let m = Mock::start(|p| match p {
        "/logo.png" | "/a.png" | "/b.png" | "/c.png" => (200, png()),
        "/logo.ico" => (
            200,
            [0, 0, 1, 0, 1, 0]
                .iter()
                .chain(&[0u8; 50])
                .copied()
                .collect(),
        ),
        "/logo.svg" => (200, b"<svg/>".to_vec()),
        _ => (404, Vec::new()),
    });
    let dir = std::env::temp_dir().join(format!("jam-logos-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = LogoCache::new(dir.clone(), 250);
    let c = Client::new();
    let url = format!("{}/logo.png", m.base);
    let f = cache.fetch(&c, &url).unwrap();
    assert_eq!(std::fs::read(&f).unwrap(), png());
    // zweites Mal aus dem Speicher
    assert_eq!(cache.fetch(&c, &url).unwrap(), f);
    assert_eq!(m.paths().len(), 1);
    assert!(cache.fetch(&c, &format!("{}/logo.ico", m.base)).is_ok());
    assert!(cache.fetch(&c, &format!("{}/logo.svg", m.base)).is_err());
    assert!(cache.fetch(&c, &format!("{}/fehlt.png", m.base)).is_err());
    assert!(cache.cached(&format!("{}/logo.svg", m.base)).is_none());
    // Grenze 250 Bytes: höchstens zwei PNG (108 Bytes); das zuletzt geladene bleibt
    for n in ["a", "b", "c"] {
        std::thread::sleep(Duration::from_millis(20));
        cache.fetch(&c, &format!("{}/{n}.png", m.base)).unwrap();
    }
    assert!(cache.bytes() <= 250, "{}", cache.bytes());
    assert!(cache.cached(&format!("{}/c.png", m.base)).is_some());
    assert!(cache.cached(&url).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
