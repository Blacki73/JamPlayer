//! Scrobbling (Y4) gegen eigene Attrappen auf 127.0.0.1: ListenBrainz und Audioscrobbler 2.0.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jam_net::scrobble::audioscrobbler::{sign, Audioscrobbler};
use jam_net::scrobble::listenbrainz::ListenBrainz;
use jam_net::scrobble::{ErrorKind, Listen, Scrobbler, ServiceConfig, ServiceId, Track};
use jam_net::Client;
use serde_json::Value;

/// Eine Anfrage an die Attrappe.
#[derive(Debug, Clone)]
struct Req {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: String,
}

type Handler = dyn Fn(&Req) -> (u16, String) + Send + Sync;

struct Mock {
    base: String,
    log: Arc<Mutex<Vec<Req>>>,
}

impl Mock {
    fn start(h: impl Fn(&Req) -> (u16, String) + Send + Sync + 'static) -> Mock {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::new()));
        let lg = log.clone();
        let h: Arc<Handler> = Arc::new(h);
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let (h, lg) = (h.clone(), lg.clone());
                std::thread::spawn(move || {
                    let mut rd = BufReader::new(s.try_clone().unwrap());
                    let mut line = String::new();
                    rd.read_line(&mut line).unwrap_or(0);
                    let mut it = line.split_whitespace();
                    let method = it.next().unwrap_or("").to_owned();
                    let path = it.next().unwrap_or("").to_owned();
                    let mut headers = HashMap::new();
                    loop {
                        let mut l = String::new();
                        if rd.read_line(&mut l).unwrap_or(0) == 0 || l.trim().is_empty() {
                            break;
                        }
                        if let Some((k, v)) = l.split_once(':') {
                            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
                        }
                    }
                    let n: usize = headers
                        .get("content-length")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    let mut body = vec![0u8; n];
                    let _ = rd.read_exact(&mut body);
                    let req = Req {
                        method,
                        path,
                        headers,
                        body: String::from_utf8_lossy(&body).into_owned(),
                    };
                    let (status, out) = h(&req);
                    lg.lock().unwrap().push(req);
                    let _ = write!(
                        s,
                        "HTTP/1.0 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{out}",
                        out.len()
                    );
                });
            }
        });
        Mock { base, log }
    }

    fn reqs(&self) -> Vec<Req> {
        self.log.lock().unwrap().clone()
    }
}

fn track(k: u32) -> Track {
    Track {
        artist: "Eigene Band".into(),
        title: format!("Lied {k}"),
        album: "Eigene Platte".into(),
        duration_secs: 180,
    }
}

fn listen(k: u32) -> Listen {
    Listen {
        track: track(k),
        listened_at: 1_700_000_000 + i64::from(k),
    }
}

/// Attrappe von ListenBrainz: Token „gut“; `offline` = 503; Titel „Kaputt“ = 400.
fn lb_mock(offline: Arc<AtomicBool>) -> Mock {
    Mock::start(move |r| {
        if offline.load(Ordering::SeqCst) {
            return (503, "{}".into());
        }
        let auth = r.headers.get("authorization").cloned().unwrap_or_default();
        if r.path == "/1/validate-token" {
            return if auth == "Token gut" {
                (
                    200,
                    r#"{"code":200,"message":"Token valid.","valid":true,"user_name":"nutzer"}"#
                        .into(),
                )
            } else {
                (
                    200,
                    r#"{"code":200,"message":"Token invalid.","valid":false}"#.into(),
                )
            };
        }
        if auth != "Token gut" {
            return (
                401,
                r#"{"code":401,"error":"Invalid authorization token."}"#.into(),
            );
        }
        let v: Value = serde_json::from_str(&r.body).unwrap_or(Value::Null);
        if v["payload"].as_array().is_some_and(|p| {
            p.iter()
                .any(|l| l["track_metadata"]["track_name"] == "Kaputt")
        }) {
            return (400, r#"{"code":400,"error":"bad listen"}"#.into());
        }
        (200, r#"{"status":"ok"}"#.into())
    })
}

/// Parameter eines Formulars.
fn form(s: &str) -> HashMap<String, String> {
    let dec = |v: &str| {
        let b = v.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' && i + 2 < b.len() + 1 {
                out.push(u8::from_str_radix(&v[i + 1..i + 3], 16).unwrap());
                i += 3;
            } else {
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    };
    s.split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (dec(k), dec(v)))
        .collect()
}

/// Attrappe der Audioscrobbler-API: Schlüssel „schluessel“, Secret „geheim“; prüft die
/// Signatur; Token „t1“ gilt nach `approved`; Sitzung „sk1“.
fn as_mock(approved: Arc<AtomicBool>, offline: Arc<AtomicBool>) -> Mock {
    Mock::start(move |r| {
        if offline.load(Ordering::SeqCst) {
            return (503, "".into());
        }
        let q = if r.method == "GET" {
            r.path.split_once('?').map(|x| x.1).unwrap_or("").to_owned()
        } else {
            r.body.clone()
        };
        let p = form(&q);
        let mut pairs: Vec<(String, String)> = p
            .iter()
            .filter(|(k, _)| *k != "api_sig")
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        pairs.sort();
        if p.get("api_key").map(String::as_str) != Some("schluessel") {
            return (403, r#"{"error":10,"message":"Invalid API key"}"#.into());
        }
        if p.get("api_sig") != Some(&sign(&pairs, "geheim")) {
            return (
                403,
                r#"{"error":13,"message":"Invalid method signature supplied"}"#.into(),
            );
        }
        if p.get("format").map(String::as_str) != Some("json") {
            return (400, "kein json".into());
        }
        match p.get("method").map(String::as_str) {
            Some("auth.getToken") => (200, r#"{"token":"t1"}"#.into()),
            Some("auth.getSession") if approved.load(Ordering::SeqCst) => (
                200,
                r#"{"session":{"name":"nutzer","key":"sk1","subscriber":0}}"#.into(),
            ),
            Some("auth.getSession") => {
                (403, r#"{"error":14,"message":"Unauthorized Token"}"#.into())
            }
            _ if p.get("sk").map(String::as_str) != Some("sk1") => {
                (403, r#"{"error":9,"message":"Invalid session key"}"#.into())
            }
            Some("track.updateNowPlaying") => (200, r#"{"nowplaying":{}}"#.into()),
            Some("track.scrobble") => {
                let n = p.keys().filter(|k| k.starts_with("artist[")).count();
                (
                    200,
                    format!(r#"{{"scrobbles":{{"@attr":{{"accepted":{n},"ignored":0}}}}}}"#),
                )
            }
            _ => (400, r#"{"error":3,"message":"Invalid Method"}"#.into()),
        }
    })
}

fn wait_idle(s: &Scrobbler) {
    let t = Instant::now();
    std::thread::sleep(Duration::from_millis(50));
    while !s.idle() {
        assert!(t.elapsed() < Duration::from_secs(10), "nicht fertig");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn listenbrainz_requests_and_errors() {
    let off = Arc::new(AtomicBool::new(false));
    let m = lb_mock(off.clone());
    let lb = ListenBrainz::new(Client::new(), m.base.clone(), "gut".into());
    assert_eq!(lb.validate().unwrap(), "nutzer");
    lb.now_playing(&track(1)).unwrap();
    lb.submit(&[listen(1)]).unwrap();
    lb.submit(&[listen(2), listen(3)]).unwrap();
    let r = m.reqs();
    let body = |k: usize| serde_json::from_str::<Value>(&r[k].body).unwrap();
    assert_eq!(r[1].method, "POST");
    assert_eq!(r[1].path, "/1/submit-listens");
    assert_eq!(body(1)["listen_type"], "playing_now");
    assert_eq!(body(2)["listen_type"], "single");
    assert_eq!(body(2)["payload"][0]["listened_at"], 1_700_000_001);
    assert_eq!(
        body(2)["payload"][0]["track_metadata"]["release_name"],
        "Eigene Platte"
    );
    assert_eq!(body(3)["listen_type"], "import");
    assert_eq!(body(3)["payload"].as_array().unwrap().len(), 2);
    let bad = ListenBrainz::new(Client::new(), m.base.clone(), "falsch".into());
    assert_eq!(bad.validate().unwrap_err().kind, ErrorKind::Auth);
    assert_eq!(bad.submit(&[listen(1)]).unwrap_err().kind, ErrorKind::Auth);
    let mut k = listen(1);
    k.track.title = "Kaputt".into();
    assert_eq!(lb.submit(&[k]).unwrap_err().kind, ErrorKind::Invalid);
    off.store(true, Ordering::SeqCst);
    assert_eq!(
        lb.submit(&[listen(1)]).unwrap_err().kind,
        ErrorKind::Network
    );
    // kein Server: Netz
    let gone = ListenBrainz::new(Client::new(), "http://127.0.0.1:9".into(), "gut".into());
    assert_eq!(
        gone.submit(&[listen(1)]).unwrap_err().kind,
        ErrorKind::Network
    );
}

#[test]
fn audioscrobbler_auth_flow_now_playing_and_batch() {
    let approved = Arc::new(AtomicBool::new(false));
    let m = as_mock(approved.clone(), Arc::new(AtomicBool::new(false)));
    let mut a = Audioscrobbler::new(Client::new(), ServiceId::LastFm, "schluessel", "geheim", "");
    a.base = format!("{}/2.0/", m.base);
    a.auth_page = format!("{}/api/auth/", m.base);
    let token = a.get_token().unwrap();
    assert_eq!(token, "t1");
    assert_eq!(
        a.auth_url(&token),
        format!("{}/api/auth/?api_key=schluessel&token=t1", m.base)
    );
    // noch nicht freigegeben
    assert_eq!(a.get_session(&token).unwrap_err().kind, ErrorKind::Auth);
    approved.store(true, Ordering::SeqCst);
    let (sk, user) = a.get_session(&token).unwrap();
    assert_eq!((sk.as_str(), user.as_str()), ("sk1", "nutzer"));
    a.session = sk;
    a.now_playing(&track(1)).unwrap();
    let listens: Vec<Listen> = (0..60).map(listen).collect();
    assert_eq!(a.scrobble(&listens).unwrap(), (50, 0));
    let r = m.reqs();
    let last = form(&r.last().unwrap().body);
    assert_eq!(last["method"], "track.scrobble");
    assert_eq!(last["artist[49]"], "Eigene Band");
    assert_eq!(last["timestamp[0]"], "1700000000");
    assert_eq!(last["album[0]"], "Eigene Platte");
    assert_eq!(last["duration[0]"], "180");
    assert!(!last.contains_key("artist[50]"));
    let np = form(&r[r.len() - 2].body);
    assert_eq!(np["method"], "track.updateNowPlaying");
    assert_eq!(np["track"], "Lied 1");
    // falsches Secret / falsche Sitzung: Anmeldefehler
    let mut w = a.clone();
    w.secret = "anders".into();
    assert_eq!(w.now_playing(&track(1)).unwrap_err().kind, ErrorKind::Auth);
    let mut w = a.clone();
    w.session = "alt".into();
    assert_eq!(w.scrobble(&listens[..1]).unwrap_err().kind, ErrorKind::Auth);
}

/// Offline vormerken (auch über einen Neustart), dann stapelweise senden.
#[test]
fn queue_offline_restart_and_batches() {
    let off = Arc::new(AtomicBool::new(true));
    let m = as_mock(Arc::new(AtomicBool::new(true)), off.clone());
    std::env::set_var("JAMPLAYER_LASTFM_URL", format!("{}/2.0/", m.base));
    let dir = std::env::temp_dir().join(format!("jam-scrobble-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let qp = dir.join("scrobble-queue.json");
    let cfg = ServiceConfig::Audioscrobbler {
        id: ServiceId::LastFm,
        key: "schluessel".into(),
        secret: "geheim".into(),
        session: "sk1".into(),
    };
    {
        let s = Scrobbler::with_backoff(Client::new(), Some(qp.clone()), Duration::from_secs(60));
        s.set_services(vec![cfg.clone()]);
        for k in 0..60 {
            s.scrobble(listen(k));
        }
        wait_idle(&s);
        assert_eq!(s.queue_len(), 60);
        let st = &s.status()[0];
        assert!(st.retry_in.is_some(), "{st:?}");
        assert!(!st.auth_failed);
    }
    let text = std::fs::read_to_string(&qp).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["entries"]
            .as_array()
            .unwrap()
            .len(),
        60
    );
    // Neustart: Warteschlange wieder da; Netz zurück, „Jetzt senden“
    let s = Scrobbler::with_backoff(Client::new(), Some(qp.clone()), Duration::from_secs(60));
    assert_eq!(s.queue_len(), 60);
    off.store(false, Ordering::SeqCst);
    s.set_services(vec![cfg]);
    s.flush();
    wait_idle(&s);
    assert_eq!(s.queue_len(), 0);
    let sizes: Vec<usize> = m
        .reqs()
        .iter()
        .filter(|r| r.body.contains("method=track.scrobble"))
        .map(|r| {
            form(&r.body)
                .keys()
                .filter(|k| k.starts_with("artist["))
                .count()
        })
        .collect();
    assert_eq!(
        sizes.iter().rev().take(2).copied().collect::<Vec<_>>(),
        [10, 50]
    );
    assert_eq!(s.status()[0].sent, 60);
    let text = std::fs::read_to_string(&qp).unwrap();
    assert!(serde_json::from_str::<Value>(&text).unwrap()["entries"]
        .as_array()
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Anmeldefehler: anhalten, einmal melden; neues Token sendet weiter. Ungültige verworfen.
#[test]
fn auth_error_notice_once_and_invalid_dropped() {
    let m = lb_mock(Arc::new(AtomicBool::new(false)));
    let s = Scrobbler::with_backoff(Client::new(), None, Duration::from_secs(60));
    let bad = ServiceConfig::ListenBrainz {
        base: m.base.clone(),
        token: "falsch".into(),
    };
    s.set_services(vec![bad]);
    s.now_playing(&track(0));
    s.scrobble(listen(1));
    wait_idle(&s);
    s.scrobble(listen(2));
    wait_idle(&s);
    let notices = s.take_notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].0, ServiceId::ListenBrainz);
    assert!(s.take_notices().is_empty());
    assert!(s.status()[0].auth_failed);
    assert_eq!(s.queue_len(), 2);
    s.set_services(vec![ServiceConfig::ListenBrainz {
        base: m.base.clone(),
        token: "gut".into(),
    }]);
    wait_idle(&s);
    assert_eq!(s.queue_len(), 0);
    assert!(!s.status()[0].auth_failed);
    let mut k = listen(3);
    k.track.title = "Kaputt".into();
    s.scrobble(k);
    wait_idle(&s);
    assert_eq!(s.queue_len(), 0);
    assert_eq!(s.status()[0].last_error.as_deref(), Some("bad listen"));
    // zwei Dienste gleichzeitig: je Dienst ein Eintrag
    let am = as_mock(
        Arc::new(AtomicBool::new(true)),
        Arc::new(AtomicBool::new(false)),
    );
    std::env::set_var("JAMPLAYER_LIBREFM_URL", format!("{}/2.0/", am.base));
    s.set_services(vec![
        ServiceConfig::ListenBrainz {
            base: m.base.clone(),
            token: "gut".into(),
        },
        ServiceConfig::Audioscrobbler {
            id: ServiceId::LibreFm,
            key: "schluessel".into(),
            secret: "geheim".into(),
            session: "sk1".into(),
        },
    ]);
    let before = m.reqs().len();
    s.scrobble(listen(4));
    wait_idle(&s);
    assert_eq!(m.reqs().len(), before + 1);
    assert!(am
        .reqs()
        .iter()
        .any(|r| r.body.contains("method=track.scrobble")));
}
