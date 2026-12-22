//! HLS live (Y2): Media-Playlist neu laden, neue Segmente holen und zu einem
//! Elementarstrom (ADTS-AAC bzw. MP3) auspacken. MPEG-TS über [`crate::ts`], rohe Segmente
//! mit ID3-Kopf direkt. Neuladen nach Target Duration (ohne neue Segmente nach der Hälfte,
//! RFC 8216 §6.3.4).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::hls::{self, Media, Playlist, Segment};
use crate::http::Client;
use crate::id3;
use crate::ts::{self, Codec};
use crate::url::Url;

/// Größtes Segment.
const MAX_SEGMENT: usize = 32 << 20;
/// Größte Playlist.
const MAX_PLAYLIST: usize = 1 << 20;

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
}

fn fetch_text(client: &Client, url: &str) -> Result<(String, Url), String> {
    let r = client.get(url, &[]).map_err(|e| format!("{url}: {e}"))?;
    let base = r.url.clone();
    let b = r
        .read_body(MAX_PLAYLIST)
        .map_err(|e| format!("{url}: {e}"))?;
    Ok((String::from_utf8_lossy(&b).into_owned(), base))
}

fn check(m: &Media) -> Result<(), String> {
    if m.map.is_some() {
        return Err("HLS: fMP4-Segmente (#EXT-X-MAP) nicht unterstützt".into());
    }
    if let Some(k) = m.segments.iter().find_map(|s| s.key.as_ref()) {
        return Err(format!(
            "HLS: verschlüsselte Segmente ({k}) nicht unterstützt"
        ));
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
        })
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
                return self.unpack(&seg, &data).map(Some);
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
        let codec = if ts::is_ts(data) {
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
                _ if d.len() >= 8 && matches!(&d[4..8], b"ftyp" | b"styp" | b"moof") => {
                    return Err("HLS: fMP4-Segmente nicht unterstützt".into())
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
        }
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
        let mut fmp4 = vec![0, 0, 0, 24];
        fmp4.extend_from_slice(b"ftypiso6");
        assert!(l.unpack(&seg(false, None), &fmp4).is_err());
    }
}
