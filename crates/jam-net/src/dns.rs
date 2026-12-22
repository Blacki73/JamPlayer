//! Rückwärtsauflösung (PTR) über UDP für die Serverwahl des Radio-Browsers (Y3b).
//!
//! Die Standardbibliothek löst Namen auf, aber keine Adressen. Diese kleine Abfrage fragt den
//! ersten erreichbaren Namensserver aus `/etc/resolv.conf` (bzw. einen vorgegebenen, Tests)
//! nach dem PTR-Eintrag einer Adresse (`in-addr.arpa`, `ip6.arpa`) und liest die Antwort
//! einschließlich komprimierter Namen.

use std::fmt::Write as _;
use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::Duration;

/// Namensserver aus `resolv.conf`-Text (höchstens drei, Port 53).
pub fn nameservers(conf: &str) -> Vec<SocketAddr> {
    conf.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some("nameserver")).then(|| w.next()).flatten()
        })
        .filter_map(|a| a.split('%').next()?.parse::<IpAddr>().ok())
        .map(|ip| SocketAddr::new(ip, 53))
        .take(3)
        .collect()
}

/// Namensserver des Systems.
pub fn system_nameservers() -> Vec<SocketAddr> {
    std::fs::read_to_string("/etc/resolv.conf")
        .map(|t| nameservers(&t))
        .unwrap_or_default()
}

/// Name der PTR-Abfrage zu `ip`.
pub fn ptr_name(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            format!("{}.{}.{}.{}.in-addr.arpa", o[3], o[2], o[1], o[0])
        }
        IpAddr::V6(v6) => {
            let mut s = String::new();
            for b in v6.octets().iter().rev() {
                let _ = write!(s, "{:x}.{:x}.", b & 0xF, b >> 4);
            }
            s + "ip6.arpa"
        }
    }
}

/// Typ PTR (Rückwärtsauflösung).
pub const TYPE_PTR: u16 = 12;
/// Typ SRV (Dienste, RFC 2782; Y6).
pub const TYPE_SRV: u16 = 33;

/// Anfrage (Kennung `id`, Typ PTR, Rekursion erwünscht).
pub fn query(id: u16, name: &str) -> Vec<u8> {
    query_type(id, name, TYPE_PTR)
}

/// Anfrage (Kennung `id`, Typ `qtype`, Klasse IN, Rekursion erwünscht).
pub fn query_type(id: u16, name: &str, qtype: u16) -> Vec<u8> {
    let mut q = Vec::with_capacity(32 + name.len());
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.split('.').filter(|l| !l.is_empty()) {
        q.push(label.len().min(63) as u8);
        q.extend_from_slice(&label.as_bytes()[..label.len().min(63)]);
    }
    q.push(0);
    q.extend_from_slice(&qtype.to_be_bytes());
    q.extend_from_slice(&[0, 1]);
    q
}

/// Namen ab `pos` lesen (mit Zeigern); Ergebnis und Stelle nach dem Namen.
fn read_name(msg: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut end = None;
    for _ in 0..64 {
        let len = *msg.get(pos)? as usize;
        if len & 0xC0 == 0xC0 {
            let ptr = ((len & 0x3F) << 8) | *msg.get(pos + 1)? as usize;
            end.get_or_insert(pos + 2);
            pos = ptr;
            continue;
        }
        if len == 0 {
            return Some((out, end.unwrap_or(pos + 1)));
        }
        let label = msg.get(pos + 1..pos + 1 + len)?;
        if !out.is_empty() {
            out.push('.');
        }
        out.push_str(&String::from_utf8_lossy(label));
        pos += 1 + len;
    }
    None
}

/// Antwortsätze vom Typ `typ` aus einer Antwort mit Kennung `id`: Lage der Daten im
/// Datagramm; `None` bei fremder oder kaputter Antwort.
fn records(id: u16, msg: &[u8], typ: u16) -> Option<Vec<(usize, usize)>> {
    if msg.len() < 12 || msg[0..2] != id.to_be_bytes() || msg[2] & 0x80 == 0 {
        return None;
    }
    let qd = u16::from_be_bytes([msg[4], msg[5]]);
    let an = u16::from_be_bytes([msg[6], msg[7]]);
    let mut pos = 12;
    for _ in 0..qd {
        pos = read_name(msg, pos)?.1 + 4;
    }
    let mut out = Vec::new();
    for _ in 0..an {
        let (_, p) = read_name(msg, pos)?;
        let t = u16::from_be_bytes([*msg.get(p)?, *msg.get(p + 1)?]);
        let len = u16::from_be_bytes([*msg.get(p + 8)?, *msg.get(p + 9)?]) as usize;
        let data = p + 10;
        msg.get(data..data + len)?;
        if t == typ {
            out.push((data, len));
        }
        pos = data + len;
    }
    Some(out)
}

/// PTR-Namen aus einer Antwort mit Kennung `id`; `None` bei fremder oder kaputter Antwort.
pub fn parse_answer(id: u16, msg: &[u8]) -> Option<Vec<String>> {
    let mut names = Vec::new();
    for (data, _) in records(id, msg, TYPE_PTR)? {
        let (n, _) = read_name(msg, data)?;
        names.push(n.trim_end_matches('.').to_owned());
    }
    Some(names)
}

/// Ein SRV-Satz (RFC 2782).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Srv {
    pub priority: u16,
    pub weight: u16,
    pub port: u16,
    /// Zielrechner ohne abschließenden Punkt; „.“ (leer) = Dienst nicht angeboten
    pub target: String,
}

/// SRV-Sätze aus einer Antwort mit Kennung `id`; `None` bei fremder oder kaputter Antwort.
pub fn parse_srv(id: u16, msg: &[u8]) -> Option<Vec<Srv>> {
    let mut out = Vec::new();
    for (data, len) in records(id, msg, TYPE_SRV)? {
        if len < 7 {
            return None;
        }
        let u = |k: usize| u16::from_be_bytes([msg[data + k], msg[data + k + 1]]);
        let (target, _) = read_name(msg, data + 6)?;
        out.push(Srv {
            priority: u(0),
            weight: u(2),
            port: u(4),
            target: target.trim_end_matches('.').to_owned(),
        });
    }
    Some(out)
}

/// Anfrage nach `name` (Typ `qtype`) an die Namensserver `servers`, der Reihe nach, je
/// `timeout`; `parse` liest die Antwort mit der Kennung.
fn ask<T>(
    name: &str,
    qtype: u16,
    servers: &[SocketAddr],
    timeout: Duration,
    parse: impl Fn(u16, &[u8]) -> Option<T>,
) -> io::Result<T> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "kein Namensserver");
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    for (k, s) in servers.iter().enumerate() {
        let id = (seed as u16) ^ (std::process::id() as u16) ^ (k as u16).wrapping_mul(7919);
        let bind: SocketAddr = if s.is_ipv4() {
            "0.0.0.0:0".parse().unwrap_or_else(|_| unreachable!())
        } else {
            "[::]:0".parse().unwrap_or_else(|_| unreachable!())
        };
        let r = (|| {
            let sock = UdpSocket::bind(bind)?;
            sock.set_read_timeout(Some(timeout))?;
            sock.connect(s)?;
            sock.send(&query_type(id, name, qtype))?;
            let mut buf = [0u8; 1500];
            loop {
                let n = sock.recv(&mut buf)?;
                if let Some(v) = parse(id, &buf[..n]) {
                    return Ok(v);
                }
            }
        })();
        match r {
            Ok(n) => return Ok(n),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// PTR-Namen zu `ip` über die Namensserver `servers` (der Reihe nach, je `timeout`).
pub fn reverse(ip: IpAddr, servers: &[SocketAddr], timeout: Duration) -> io::Result<Vec<String>> {
    ask(&ptr_name(ip), TYPE_PTR, servers, timeout, parse_answer)
}

/// SRV-Sätze zu `name` (z. B. `_api._tcp.radio-browser.info`, Y6) über die Namensserver
/// `servers`, nach Priorität geordnet (innerhalb einer Priorität in der Reihenfolge der
/// Antwort); Sätze mit leerem Ziel („.“) entfallen.
pub fn srv(name: &str, servers: &[SocketAddr], timeout: Duration) -> io::Result<Vec<Srv>> {
    let mut v = ask(name, TYPE_SRV, servers, timeout, parse_srv)?;
    v.retain(|s| !s.target.is_empty());
    v.sort_by_key(|s| s.priority);
    Ok(v)
}

/// Antwort eines Namensservers auf die Anfrage `q` mit den SRV-Sätzen `recs` (Priorität,
/// Gewicht, Port, Ziel; für eigene Testserver). Fragt `q` nicht nach SRV, bleibt die Antwort
/// leer.
pub fn srv_answer(q: &[u8], recs: &[(u16, u16, u16, &str)]) -> Vec<u8> {
    let mut a = q.to_vec();
    a[2] |= 0x80;
    a[3] = 0x80;
    let is_srv = q.len() >= 4 && q[q.len() - 4..q.len() - 2] == TYPE_SRV.to_be_bytes();
    let recs = if is_srv { recs } else { &[] };
    a[6..8].copy_from_slice(&(recs.len() as u16).to_be_bytes());
    for (prio, weight, port, target) in recs {
        a.extend_from_slice(&[0xC0, 12, 0, TYPE_SRV as u8, 0, 1, 0, 0, 0, 60]);
        let mut d = Vec::new();
        for x in [prio, weight, port] {
            d.extend_from_slice(&x.to_be_bytes());
        }
        for l in target.split('.').filter(|l| !l.is_empty()) {
            d.push(l.len() as u8);
            d.extend_from_slice(l.as_bytes());
        }
        d.push(0);
        a.extend_from_slice(&(d.len() as u16).to_be_bytes());
        a.extend(d);
    }
    a
}

/// Antwort eines Namensservers auf die Anfrage `q` mit den PTR-Namen `names` (für eigene
/// Testserver).
pub fn ptr_answer(q: &[u8], names: &[&str]) -> Vec<u8> {
    let mut a = q.to_vec();
    a[2] |= 0x80;
    a[3] = 0x80;
    a[6..8].copy_from_slice(&(names.len() as u16).to_be_bytes());
    for n in names {
        a.extend_from_slice(&[0xC0, 12, 0, 12, 0, 1, 0, 0, 0, 60]);
        let mut d = Vec::new();
        for l in n.split('.') {
            d.push(l.len() as u8);
            d.extend_from_slice(l.as_bytes());
        }
        d.push(0);
        a.extend_from_slice(&(d.len() as u16).to_be_bytes());
        a.extend(d);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_queries_and_answers() {
        assert_eq!(
            ptr_name("192.0.2.7".parse().unwrap()),
            "7.2.0.192.in-addr.arpa"
        );
        let v6 = ptr_name("2001:db8::1".parse().unwrap());
        assert!(v6.starts_with("1.0.0.0.0.0.0.0."), "{v6}");
        assert!(v6.ends_with("8.b.d.0.1.0.0.2.ip6.arpa"), "{v6}");
        let conf = "# x\nnameserver 127.0.0.53\nsearch lan\nnameserver fe80::1%eth0\n";
        assert_eq!(
            nameservers(conf),
            [
                "127.0.0.53:53".parse::<SocketAddr>().unwrap(),
                "[fe80::1]:53".parse().unwrap()
            ]
        );
        let q = query(0x1234, "7.2.0.192.in-addr.arpa");
        let a = ptr_answer(&q, &["de1.example.test", "x.example.test"]);
        assert_eq!(
            parse_answer(0x1234, &a).unwrap(),
            ["de1.example.test", "x.example.test"]
        );
        assert!(parse_answer(0x1235, &a).is_none());
        assert!(parse_answer(0x1234, &q).is_none());
        assert!(parse_answer(0x1234, &a[..a.len() - 3]).is_none());
    }

    /// Eigener Namensserver auf 127.0.0.1: erster Server schweigt, der zweite antwortet.
    #[test]
    fn reverse_over_udp() {
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        let srv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = srv.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut b = [0u8; 512];
            let (n, from) = srv.recv_from(&mut b).unwrap();
            let _ = srv.send_to(&ptr_answer(&b[..n], &["eigener.test"]), from);
        });
        let names = reverse(
            "127.0.0.1".parse().unwrap(),
            &[silent.local_addr().unwrap(), addr],
            Duration::from_millis(300),
        )
        .unwrap();
        assert_eq!(names, ["eigener.test"]);
        drop(silent);
    }

    /// Y6: SRV-Anfrage und -Antwort; leeres Ziel entfällt, nach Priorität geordnet.
    #[test]
    fn srv_records() {
        let q = query_type(0x4242, "_api._tcp.radio-browser.info", TYPE_SRV);
        assert_eq!(&q[q.len() - 4..], &[0, 33, 0, 1]);
        let a = srv_answer(
            &q,
            &[
                (20, 1, 443, "b.example.test"),
                (10, 5, 443, "a.example.test"),
            ],
        );
        let v = parse_srv(0x4242, &a).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].target, "b.example.test");
        assert_eq!((v[1].priority, v[1].weight, v[1].port), (10, 5, 443));
        // PTR-Antwort enthält keine SRV-Sätze
        assert_eq!(parse_srv(0x4242, &ptr_answer(&q, &["x.test"])).unwrap(), []);
        assert!(parse_srv(0x4243, &a).is_none());
        // über UDP
        let s = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = s.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut b = [0u8; 512];
            let (n, from) = s.recv_from(&mut b).unwrap();
            let recs = [
                (20, 1, 443, "b.test"),
                (5, 1, 443, ""),
                (10, 1, 443, "a.test"),
            ];
            let _ = s.send_to(&srv_answer(&b[..n], &recs), from);
        });
        let v = srv(
            "_api._tcp.example.test",
            &[addr],
            Duration::from_millis(500),
        )
        .unwrap();
        let t: Vec<&str> = v.iter().map(|s| s.target.as_str()).collect();
        assert_eq!(t, ["a.test", "b.test"]);
    }
}
