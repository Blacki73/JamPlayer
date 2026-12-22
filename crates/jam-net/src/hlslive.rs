//! HLS live (Y2): Media-Playlist neu laden, neue Segmente holen und zu einem
//! Elementarstrom (ADTS-AAC bzw. MP3) auspacken. MPEG-TS über [`crate::ts`], rohe Segmente
//! mit ID3-Kopf direkt, fMP4 mit AAC-LC über [`crate::fmp4`] (Y6). Segmente mit
//! `METHOD=AES-128` werden mit AES-128-CBC entschlüsselt (Y6, RFC 8216 §5.2: Schlüssel von der
//! `URI`, IV aus dem Tag oder die Folgenummer; PKCS7-Auffüllung). Neuladen nach Target
//! Duration (ohne neue Segmente nach der Hälfte, RFC 8216 §6.3.4).

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use aes::cipher::{block_padding::Pkcs7, BlockModeDecrypt, KeyIvInit};

use crate::fmp4;
use crate::hls::{self, Key, Map, Media, Playlist, Segment};
use crate::http::Client;
use crate::id3;
use crate::ts::{self, Codec};
use crate::url::Url;

/// Größtes Segment.
const MAX_SEGMENT: usize = 32 << 20;
/// Größte Playlist.
const MAX_PLAYLIST: usize = 1 << 20;
/// Größter Initialisierungsabschnitt.
const MAX_INIT: usize = 1 << 20;
/// Höchstens so viele Schlüssel im Speicher.
const MAX_KEYS: usize = 16;

/// Ausgepacktes Segment.
#[derive(Debug, Default)]
pub struct Chunk {
    pub bytes: Vec<u8>,
    /// Titel (`#EXTINF`, ID3) in dieser Reihenfolge; der letzte gilt
    pub titles: Vec<String>,
    /// neuer Teilstrom (Diskontinuität, anderes Format, Lücke): Dekoder neu anlegen
    pub restart: bool,
    /// Dauer laut Playlist (Sekunden)
    pub duration: f64,
}

/// Laufende HLS-Wiedergabe.
pub struct HlsLive {
    pub media_url: String,
    /// Bit/s der gewählten Variante
    pub bandwidth: Option<u64>,
    target: Duration,
    ended: bool,
    next_seq: u64,
    pending: VecDeque<Segment>,
    last_reload: Instant,
    last_had_new: bool,
    demux: ts::Demuxer,
    pub codec: Option<Codec>,
    /// geladene Schlüssel (Adresse → Schlüssel)
    keys: HashMap<String, [u8; 16]>,
    /// fMP4: geltender Initialisierungsabschnitt
    init: Option<Box<(Map, fmp4::Init)>>,
}

/// AES-128-CBC mit PKCS7 entschlüsseln (Y6).
pub fn decrypt_aes128(key: &[u8; 16], iv: &[u8; 16], data: &[u8]) -> Result<Vec<u8>, String> {
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return Err("HLS: verschlüsseltes Segment hat keine ganze Blockzahl".into());
    }
    let mut buf = data.to_vec();
    let n = cbc::Decryptor::<aes::Aes128>::new(key.into(), iv.into())
        .decrypt_padded::<Pkcs7>(&mut buf)
        .map_err(|_| "HLS: Entschlüsseln fehlgeschlagen (falscher Schlüssel?)".to_owned())?
        .len();
    buf.truncate(n);
    Ok(buf)
}

/// IV eines Segments: aus dem Tag, sonst die Folgenummer als 128-Bit-Zahl (RFC 8216 §5.2).
pub fn segment_iv(key: &Key, seq: u64) -> [u8; 16] {
    key.iv.unwrap_or_else(|| u128::from(seq).to_be_bytes())
}

fn fetch_text(client: &Client, url: &str) -> Result<(String, Url), String> {
    let r = client.get(url, &[]).map_err(|e| format!("{url}: {e}"))?;
    let base = r.url.clone();
    let b = r
        .read_body(MAX_PLAYLIST)
        .map_err(|e| format!("{url}: {e}"))?;
    Ok((String::from_utf8_lossy(&b).into_owned(), base))
}

fn check_key(k: &Key) -> Result<(), String> {
    if k.method != "AES-128" {
        return Err(format!(
            "HLS: verschlüsselte Segmente ({}) nicht unterstützt",
            k.method
        ));
    }
    if k.uri.is_none() {
        return Err("HLS: Schlüssel ohne URI".into());
    }
    Ok(())
}

fn check(m: &Media) -> Result<(), String> {
    for s in &m.segments {
        if let Some(k) = &s.key {
            check_key(k)?;
        }
        if let Some(k) = s.map.as_ref().and_then(|m| m.key.as_ref()) {
            check_key(k)?;
            if k.iv.is_none() {
                return Err("HLS: verschlüsselter Initialisierungsabschnitt ohne IV".into());
            }
        }
    }
    Ok(())
}

impl HlsLive {
    /// Beginnt mit der schon geladenen Playlist `text` von `base`; bei einer Master-Playlist
    /// wird die Variante nach `max_bps` gewählt.
    pub fn start(
        client: &Client,
        text: &str,
        base: &Url,
        max_bps: Option<u64>,
    ) -> Result<HlsLive, String> {
        let mut bandwidth = None;
        let (media, media_url) = match hls::parse(text, base) {
            Some(Playlist::Media(m)) => (m, base.to_string()),
            Some(Playlist::Master(v)) => {
                let chosen = hls::choose(&v, max_bps).ok_or("HLS: keine Variante")?;
                bandwidth = Some(chosen.bandwidth).filter(|&b| b > 0);
                let (t, b) = fetch_text(client, &chosen.uri)?;
                match hls::parse(&t, &b) {
                    Some(Playlist::Media(m)) => (m, b.to_string()),
                    _ => return Err(format!("{}: keine Media-Playlist", chosen.uri)),
                }
            }
            None => return Err("keine HLS-Playlist".into()),
        };
        check(&media)?;
        let first = hls::start_index(&media);
        let pending: VecDeque<Segment> = media.segments[first..].iter().cloned().collect();
        let next_seq = media.segments.last().map_or(0, |s| s.seq + 1);
        Ok(HlsLive {
            media_url,
            bandwidth,
            target: media.target,
            ended: media.ended,
            next_seq,
            pending,
            last_reload: Instant::now(),
            last_had_new: true,
            demux: ts::Demuxer::default(),
            codec: None,
            keys: HashMap::new(),
            init: None,
        })
    }

    /// Schlüssel laden (bzw. aus dem Speicher).
    fn key(&mut self, client: &Client, k: &Key) -> Result<[u8; 16], String> {
        let uri = k.uri.as_deref().ok_or("HLS: Schlüssel ohne URI")?;
        if let Some(v) = self.keys.get(uri) {
            return Ok(*v);
        }
        let r = client
            .get(uri, &[])
            .map_err(|e| format!("HLS-Schlüssel {uri}: {e}"))?;
        let b = r
            .read_body(64)
            .map_err(|e| format!("HLS-Schlüssel {uri}: {e}"))?;
        let v: [u8; 16] = b
            .as_slice()
            .try_into()
            .map_err(|_| format!("HLS-Schlüssel {uri}: {} statt 16 Byte", b.len()))?;
        if self.keys.len() >= MAX_KEYS {
            self.keys.clear();
        }
        self.keys.insert(uri.to_owned(), v);
        Ok(v)
    }

    /// Daten eines Segments bzw. Abschnitts entschlüsseln (ohne Schlüssel unverändert).
    fn decrypt(
        &mut self,
        client: &Client,
        key: Option<&Key>,
        seq: u64,
        data: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        match key {
            None => Ok(data),
            Some(k) => {
                let v = self.key(client, k)?;
                decrypt_aes128(&v, &segment_iv(k, seq), &data)
            }
        }
    }

    /// fMP4: Initialisierungsabschnitt des Segments laden, wenn er neu ist; `true` = neu.
    fn load_init(&mut self, client: &Client, map: &Map) -> Result<bool, String> {
        if self.init.as_ref().is_some_and(|b| b.0 == *map) {
            return Ok(false);
        }
        let range = map
            .range
            .map(|(n, o)| format!("bytes={o}-{}", o + n.saturating_sub(1)));
        let headers: Vec<(&str, &str)> = range
            .as_deref()
            .map(|r| vec![("Range", r)])
            .unwrap_or_default();
        let r = client
            .get(&map.uri, &headers)
            .map_err(|e| format!("{}: {e}", map.uri))?;
        let partial = r.status == 206;
        let mut data = r
            .read_body(MAX_INIT)
            .map_err(|e| format!("{}: {e}", map.uri))?;
        // Server ohne Bereiche: ganzen Abschnitt erhalten, selbst ausschneiden
        if let (Some((n, o)), false) = (map.range, partial) {
            let (o, n) = (o as usize, n as usize);
            data = data
                .get(o..o + n)
                .ok_or_else(|| format!("{}: Bereich außerhalb", map.uri))?
                .to_vec();
        }
        let data = self.decrypt(client, map.key.as_ref(), 0, data)?;
        let init = fmp4::parse_init(&data)?;
        self.init = Some(Box::new((map.clone(), init)));
        Ok(true)
    }

    /// Playlist neu laden und neue Segmente vormerken.
    fn reload(&mut self, client: &Client) -> Result<(), String> {
        self.last_reload = Instant::now();
        let (t, b) = fetch_text(client, &self.media_url)?;
        let Some(Playlist::Media(m)) = hls::parse(&t, &b) else {
            return Err(format!("{}: keine Media-Playlist", self.media_url));
        };
        check(&m)?;
        self.target = m.target;
        self.ended = m.ended;
        let first = m.segments.first().map_or(self.next_seq, |s| s.seq);
        let mut new = false;
        for (k, mut s) in m.segments.into_iter().enumerate() {
            if s.seq < self.next_seq {
                continue;
            }
            // zurückgefallen (Segmente schon aus dem Fenster): Lücke = neuer Teilstrom
            if k == 0 && first > self.next_seq {
                s.discontinuity = true;
            }
            self.next_seq = s.seq + 1;
            self.pending.push_back(s);
            new = true;
        }
        self.last_had_new = new;
        Ok(())
    }

    /// Nächstes Segment (wartet bei Live-Playlists auf neue); `None` = Ende bzw. `sleep`
    /// lieferte `false` (geschlossen).
    pub fn next_chunk(
        &mut self,
        client: &Client,
        sleep: &dyn Fn(Duration) -> bool,
    ) -> Result<Option<Chunk>, String> {
        loop {
            if let Some(seg) = self.pending.pop_front() {
                let r = client.get(&seg.uri, &[]);
                let data = match r {
                    Ok(r) => r
                        .read_body(MAX_SEGMENT)
                        .map_err(|e| format!("{}: {e}", seg.uri))?,
                    // Segment schon verschwunden: überspringen, danach neuer Teilstrom
                    Err(crate::http::HttpError::Status(404 | 410, _)) => {
                        if let Some(n) = self.pending.front_mut() {
                            n.discontinuity = true;
                        }
                        continue;
                    }
                    Err(e) => return Err(format!("{}: {e}", seg.uri)),
                };
                let data = self.decrypt(client, seg.key.as_ref(), seg.seq, data)?;
                let new_init = match &seg.map {
                    Some(m) => self.load_init(client, m)?,
                    None => {
                        self.init = None;
                        false
                    }
                };
                let had_codec = self.codec.is_some();
                let mut c = self.unpack(&seg, &data)?;
                // neuer Initialisierungsabschnitt (anderes AAC-Format möglich): Dekoder neu
                c.restart |= new_init && had_codec;
                return Ok(Some(c));
            }
            if self.ended {
                return Ok(None);
            }
            let wait = if self.last_had_new {
                self.target
            } else {
                self.target / 2
            };
            let left = wait.saturating_sub(self.last_reload.elapsed());
            if !sleep(left) {
                return Ok(None);
            }
            self.reload(client)?;
        }
    }

    /// Segment auspacken.
    pub fn unpack(&mut self, seg: &Segment, data: &[u8]) -> Result<Chunk, String> {
        let mut c = Chunk {
            restart: seg.discontinuity,
            duration: seg.duration,
            ..Chunk::default()
        };
        c.titles.extend(seg.title.clone());
        let codec = if let Some(init) = self
            .init
            .as_ref()
            .map(|b| &b.1)
            .filter(|_| fmp4::is_fmp4(data))
        {
            fmp4::to_adts(init, data, &mut c.bytes)?;
            Codec::Aac
        } else if ts::is_ts(data) {
            if seg.discontinuity {
                self.demux.reset();
            }
            let mut meta = Vec::new();
            self.demux.push(data, &mut c.bytes, &mut meta);
            self.demux.finish(&mut meta);
            c.titles.extend(meta.iter().filter_map(|m| id3::display(m)));
            match (self.demux.codec, self.demux.unsupported) {
                (Some(codec), _) => codec,
                (None, Some(ty)) => {
                    return Err(format!(
                        "HLS: Audioformat 0x{ty:02X} im Transportstrom nicht unterstützt"
                    ))
                }
                (None, None) => return Err("HLS: kein Audio im Transportstrom".into()),
            }
        } else {
            let mut d = data;
            while let Some(n) = id3::tag_len(d) {
                let n = n.min(d.len());
                c.titles.extend(id3::display(&d[..n]));
                d = &d[n..];
            }
            let codec = match d {
                [0xFF, b, ..] if b & 0xF6 == 0xF0 => Codec::Aac,
                [0xFF, b, ..] if b & 0xE0 == 0xE0 && (b >> 1) & 3 != 0 => Codec::Mp3,
                _ if fmp4::is_fmp4(d) => {
                    return Err(
                        "HLS: fMP4-Segment ohne Initialisierungsabschnitt (#EXT-X-MAP)".into(),
                    )
                }
                // Segment beginnt mitten im Rahmen: Format wie bisher (Elementarstrom läuft weiter)
                _ => match self.codec {
                    Some(c) if !seg.discontinuity => c,
                    _ => return Err("HLS: Segmentformat nicht erkannt".into()),
                },
            };
            c.bytes.extend_from_slice(d);
            codec
        };
        if self.codec.is_some_and(|old| old != codec) {
            c.restart = true;
        }
        self.codec = Some(codec);
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(disc: bool, title: Option<&str>) -> Segment {
        Segment {
            seq: 0,
            uri: String::new(),
            duration: 2.0,
            title: title.map(str::to_owned),
            discontinuity: disc,
            key: None,
            map: None,
        }
    }

    fn live() -> HlsLive {
        HlsLive {
            media_url: String::new(),
            bandwidth: None,
            target: Duration::from_secs(2),
            ended: true,
            next_seq: 0,
            pending: VecDeque::new(),
            last_reload: Instant::now(),
            last_had_new: true,
            demux: ts::Demuxer::default(),
            codec: None,
            keys: HashMap::new(),
            init: None,
        }
    }

    /// Y6: AES-128-CBC mit PKCS7 (Prüfwerte aus der Doku von `cbc`), IV aus der Folgenummer.
    #[test]
    fn aes128_cbc_and_iv() {
        let key = [0x42; 16];
        let iv = [0x24; 16];
        let ct = [
            0xc7, 0xfe, 0x24, 0x7e, 0xf9, 0x7b, 0x21, 0xf0, 0x7c, 0xbd, 0xd2, 0x6c, 0xb5, 0xd3,
            0x46, 0xbf, 0xd2, 0x78, 0x67, 0xcb, 0x00, 0xd9, 0x48, 0x67, 0x23, 0xe1, 0x59, 0x97,
            0x8f, 0xb9, 0xa5, 0xf9, 0x14, 0xcf, 0xb2, 0x28, 0xa7, 0x10, 0xde, 0x41, 0x71, 0xe3,
            0x96, 0xe7, 0xb6, 0xcf, 0x85, 0x9e,
        ];
        assert_eq!(
            decrypt_aes128(&key, &iv, &ct).unwrap(),
            b"hello world! this is my plaintext."
        );
        assert!(decrypt_aes128(&[0x43; 16], &iv, &ct).is_err());
        assert!(decrypt_aes128(&key, &iv, &ct[..20]).is_err());
        let k = Key {
            method: "AES-128".into(),
            uri: Some("k".into()),
            iv: None,
        };
        let mut want = [0u8; 16];
        want[14] = 1;
        want[15] = 2;
        assert_eq!(segment_iv(&k, 258), want);
        let k = Key {
            iv: Some([9; 16]),
            ..k
        };
        assert_eq!(segment_iv(&k, 258), [9; 16]);
    }

    /// Y6: fMP4-Segment mit Initialisierungsabschnitt wird zu ADTS.
    #[test]
    fn unpack_fmp4() {
        let mut l = live();
        let init_data = fmp4::build::init(1, &[0x12, 0x08]);
        let map = Map {
            uri: "i".into(),
            range: None,
            key: None,
        };
        l.init = Some(Box::new((map, fmp4::parse_init(&init_data).unwrap())));
        let seg_data = fmp4::build::segment(1, 0, &[vec![1, 2], vec![3]]);
        let c = l.unpack(&seg(false, Some("A - B")), &seg_data).unwrap();
        assert_eq!(l.codec, Some(Codec::Aac));
        assert_eq!(c.bytes.len(), 7 + 2 + 7 + 1);
        assert_eq!(&c.bytes[..2], &[0xFF, 0xF1]);
        // ohne Initialisierungsabschnitt: Meldung
        l.init = None;
        let e = l.unpack(&seg(false, None), &seg_data).unwrap_err();
        assert!(e.contains("EXT-X-MAP"), "{e}");
    }

    #[test]
    fn unpack_raw_and_ts() {
        let mut l = live();
        let mut raw = id3::tests::tag("A", "B");
        raw.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x00, 1, 2, 3]);
        let c = l.unpack(&seg(false, Some("X - Y")), &raw).unwrap();
        assert_eq!(c.bytes, [0xFF, 0xFB, 0x90, 0x00, 1, 2, 3]);
        assert_eq!(c.titles, ["X - Y", "A - B"]);
        assert_eq!(l.codec, Some(Codec::Mp3));
        assert!(!c.restart);
        // anderes Format ohne Diskontinuität: trotzdem neuer Teilstrom
        let ts = ts::tests::mux(&[0xFF, 0xF1, 0x50, 0x80, 9, 9], 0x0F, None);
        let c = l.unpack(&seg(false, None), &ts).unwrap();
        assert_eq!(c.bytes, [0xFF, 0xF1, 0x50, 0x80, 9, 9]);
        assert!(c.restart);
        assert_eq!(l.codec, Some(Codec::Aac));
        let mut f = vec![0, 0, 0, 24];
        f.extend_from_slice(b"ftypiso6");
        assert!(l.unpack(&seg(false, None), &f).is_err());
    }
}
