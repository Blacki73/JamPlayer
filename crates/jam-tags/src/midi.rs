//! Standard MIDI File (SMF, Format 0/1/2, auch `.kar` und RIFF-`RMID`) nach der öffentlichen
//! Beschreibung der MIDI Manufacturers Association (F4): Ereignisse aller Spuren nach Zeit
//! geordnet, Zeiten in Sekunden über die Tempokarte, Titel und Dauer.

use std::path::Path;
use std::time::Duration;

/// Kanalnachricht zu einer Zeit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    /// Sekunden ab Beginn.
    pub time: f64,
    /// Statusbyte (`0x80`–`0xEF`).
    pub status: u8,
    pub data1: u8,
    pub data2: u8,
}

impl Event {
    /// Kanal 0–15.
    pub fn channel(&self) -> u8 {
        self.status & 0x0f
    }

    /// Befehl (`0x80` Note aus, `0x90` Note an, `0xB0` Regler, `0xC0` Programm …).
    pub fn command(&self) -> u8 {
        self.status & 0xf0
    }

    /// Note an mit Anschlag > 0.
    pub fn is_note_on(&self) -> bool {
        self.command() == 0x90 && self.data2 > 0
    }
}

/// Gelesene MIDI-Datei.
#[derive(Debug, Clone, PartialEq)]
pub struct Smf {
    pub format: u16,
    pub tracks: u16,
    /// Kanalnachrichten aller Spuren, nach Zeit geordnet (bei gleicher Zeit in Spur- und
    /// Dateireihenfolge).
    pub events: Vec<Event>,
    /// Ende der längsten Spur (`End of Track`).
    pub duration: Duration,
    /// Titel: Name der ersten Spur bzw. `@T`-Text einer Karaoke-Datei.
    pub title: Option<String>,
    /// Copyright-Vermerk.
    pub copyright: Option<String>,
    /// Liedtext vorhanden (Lyric-Ereignisse oder Karaoke-Text).
    pub karaoke: bool,
}

fn bad(s: &str) -> String {
    format!("MIDI: {s}")
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl Reader<'_> {
    fn u8(&mut self) -> Result<u8, String> {
        let v = *self.b.get(self.p).ok_or_else(|| bad("Spur zu kurz"))?;
        self.p += 1;
        Ok(v)
    }

    fn var(&mut self) -> Result<u32, String> {
        let mut v = 0u32;
        for _ in 0..4 {
            let c = self.u8()?;
            v = (v << 7) | u32::from(c & 0x7f);
            if c & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(bad("Längenangabe zu lang"))
    }

    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.p.checked_add(n).filter(|&e| e <= self.b.len());
        let end = end.ok_or_else(|| bad("Ereignis zu lang"))?;
        let s = &self.b[self.p..end];
        self.p = end;
        Ok(s)
    }
}

/// Text in Latin-1 bzw. UTF-8, ohne Steuerzeichen am Rand.
fn text(b: &[u8]) -> String {
    let s = String::from_utf8(b.to_vec())
        .unwrap_or_else(|_| b.iter().map(|&c| char::from(c)).collect());
    s.trim_matches(|c: char| c.is_control() || c.is_whitespace())
        .to_owned()
}

/// Rohes Ereignis einer Spur in Ticks.
enum Raw {
    Msg(u8, u8, u8),
    Tempo(u32),
}

struct TrackData {
    events: Vec<(u64, Raw)>,
    end: u64,
    name: Option<String>,
    copyright: Option<String>,
    kar_title: Option<String>,
    lyrics: bool,
}

fn parse_track(b: &[u8]) -> Result<TrackData, String> {
    let mut r = Reader { b, p: 0 };
    let mut t = TrackData {
        events: Vec::new(),
        end: 0,
        name: None,
        copyright: None,
        kar_title: None,
        lyrics: false,
    };
    let mut tick = 0u64;
    let mut running = 0u8;
    while r.p < b.len() {
        tick += u64::from(r.var()?);
        let mut st = r.u8()?;
        if st < 0x80 {
            // laufender Status: Byte ist schon das erste Datenbyte
            if running == 0 {
                return Err(bad("Datenbyte ohne Status"));
            }
            r.p -= 1;
            st = running;
        }
        match st {
            0x80..=0xef => {
                running = st;
                let d1 = r.u8()? & 0x7f;
                let d2 = if matches!(st & 0xf0, 0xc0 | 0xd0) {
                    0
                } else {
                    r.u8()? & 0x7f
                };
                t.events.push((tick, Raw::Msg(st, d1, d2)));
            }
            0xf0 | 0xf7 => {
                running = 0;
                let n = r.var()? as usize;
                r.take(n)?;
            }
            0xff => {
                running = 0;
                let kind = r.u8()?;
                let n = r.var()? as usize;
                let d = r.take(n)?;
                match kind {
                    0x2f => {
                        t.end = tick;
                        break;
                    }
                    0x51 if d.len() >= 3 => {
                        let us = (u32::from(d[0]) << 16) | (u32::from(d[1]) << 8) | u32::from(d[2]);
                        t.events.push((tick, Raw::Tempo(us.max(1))));
                    }
                    0x03 if t.name.is_none() => t.name = Some(text(d)).filter(|s| !s.is_empty()),
                    0x02 if t.copyright.is_none() => {
                        t.copyright = Some(text(d)).filter(|s| !s.is_empty())
                    }
                    0x05 => t.lyrics = true,
                    0x01 => {
                        // Karaoke (.kar): „@T“ Titel, sonst Silben des Liedtexts
                        let s = text(d);
                        if let Some(title) = s.strip_prefix("@T") {
                            if t.kar_title.is_none() && !title.trim().is_empty() {
                                t.kar_title = Some(title.trim().to_owned());
                            }
                        } else if !s.starts_with('@') && !s.is_empty() {
                            t.lyrics = true;
                        }
                    }
                    _ => {}
                }
            }
            _ => return Err(bad("unbekanntes Statusbyte")),
        }
        t.end = tick;
    }
    Ok(t)
}

/// MIDI-Daten (SMF, auch in RIFF `RMID`) an der Kennung erkennen.
pub fn sniff(head: &[u8]) -> bool {
    head.starts_with(b"MThd") || (head.starts_with(b"RIFF") && head.get(8..12) == Some(b"RMID"))
}

/// Wie [`sniff`] für eine Datei.
pub fn sniff_file(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 12];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok_and(|_| sniff(&head))
}

/// SMF-Daten aus einem RIFF-`RMID` (Chunk `data`).
fn unwrap_rmid(b: &[u8]) -> Option<&[u8]> {
    let mut p = 12;
    while p + 8 <= b.len() {
        let len = u32::from_le_bytes(b[p + 4..p + 8].try_into().ok()?) as usize;
        if &b[p..p + 4] == b"data" {
            return b.get(p + 8..(p + 8 + len).min(b.len()));
        }
        p = p + 8 + len + (len & 1);
    }
    None
}

/// MIDI-Datei aus Bytes lesen.
pub fn parse(bytes: &[u8]) -> Result<Smf, String> {
    let b = if bytes.starts_with(b"RIFF") {
        unwrap_rmid(bytes).ok_or_else(|| bad("RMID ohne Daten"))?
    } else {
        bytes
    };
    if !b.starts_with(b"MThd") || b.len() < 14 {
        return Err(bad("keine MIDI-Datei"));
    }
    let hlen = u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as usize;
    let format = u16::from_be_bytes([b[8], b[9]]);
    let ntracks = u16::from_be_bytes([b[10], b[11]]);
    let division = u16::from_be_bytes([b[12], b[13]]);
    if division == 0 {
        return Err(bad("Zeitbasis 0"));
    }
    let mut p = 8 + hlen;
    let mut tracks = Vec::new();
    while p + 8 <= b.len() && tracks.len() < usize::from(ntracks) {
        let len = u32::from_be_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]) as usize;
        let data = &b[p + 8..(p + 8 + len).min(b.len())];
        if &b[p..p + 4] == b"MTrk" {
            tracks.push(parse_track(data)?);
        }
        p = p.saturating_add(8 + len);
    }
    if tracks.is_empty() {
        return Err(bad("keine Spur"));
    }
    // Alle Ereignisse nach Tick (stabil: Spur- und Dateireihenfolge bleiben)
    let mut all: Vec<(u64, usize, &Raw)> = Vec::new();
    for (k, t) in tracks.iter().enumerate() {
        all.extend(t.events.iter().map(|(tick, e)| (*tick, k, e)));
    }
    all.sort_by_key(|(tick, k, _)| (*tick, *k));
    let end_tick = tracks.iter().map(|t| t.end).max().unwrap_or(0);
    // Tempokarte: Ticks → Sekunden
    let smpte = division & 0x8000 != 0;
    let ticks_per_sec_smpte = if smpte {
        let fps = match (division >> 8) as u8 as i8 {
            -29 => 29.97,
            f => f64::from(-f),
        };
        fps * f64::from(division & 0xff)
    } else {
        0.0
    };
    let tpq = f64::from(division & 0x7fff);
    let mut tempo = 500_000f64;
    let (mut last_tick, mut secs) = (0u64, 0f64);
    let mut to_secs = |tick: u64, tempo: f64| -> f64 {
        let dt = tick.saturating_sub(last_tick) as f64;
        secs += if smpte {
            dt / ticks_per_sec_smpte
        } else {
            dt * tempo / (tpq * 1e6)
        };
        last_tick = last_tick.max(tick);
        secs
    };
    let mut events = Vec::with_capacity(all.len());
    for (tick, _, e) in all {
        let time = to_secs(tick, tempo);
        match e {
            Raw::Tempo(us) => tempo = f64::from(*us),
            Raw::Msg(status, data1, data2) => events.push(Event {
                time,
                status: *status,
                data1: *data1,
                data2: *data2,
            }),
        }
    }
    let end = to_secs(end_tick, tempo);
    let first = &tracks[0];
    let title = tracks
        .iter()
        .find_map(|t| t.kar_title.clone())
        .or_else(|| first.name.clone());
    Ok(Smf {
        format,
        tracks: tracks.len() as u16,
        events,
        // H2: unendliche/riesige Werte (extreme Tempi) → keine Panik
        duration: Duration::try_from_secs_f64(end.max(0.0)).unwrap_or(Duration::MAX),
        title,
        copyright: tracks.iter().find_map(|t| t.copyright.clone()),
        karaoke: tracks.iter().any(|t| t.lyrics),
    })
}

/// MIDI-Datei lesen.
pub fn read(path: &Path) -> Result<Smf, String> {
    parse(&std::fs::read(path).map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var(mut v: u32) -> Vec<u8> {
        let mut out = vec![(v & 0x7f) as u8];
        v >>= 7;
        while v > 0 {
            out.insert(0, 0x80 | (v & 0x7f) as u8);
            v >>= 7;
        }
        out
    }

    fn smf(division: u16, tracks: &[Vec<u8>]) -> Vec<u8> {
        let mut b = b"MThd".to_vec();
        b.extend_from_slice(&6u32.to_be_bytes());
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
        b.extend_from_slice(&division.to_be_bytes());
        for t in tracks {
            b.extend_from_slice(b"MTrk");
            b.extend_from_slice(&(t.len() as u32).to_be_bytes());
            b.extend_from_slice(t);
        }
        b
    }

    #[test]
    fn tempo_map_running_status_and_title() {
        // Spur 0: Name, Tempo 120 bpm, nach 2 Vierteln Tempo 60 bpm, Ende nach 4 Vierteln
        let mut t0 = vec![0, 0xff, 0x03, 4];
        t0.extend_from_slice(b"Lied");
        t0.extend_from_slice(&[0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20]);
        t0.extend(var(960));
        t0.extend_from_slice(&[0xff, 0x51, 3, 0x0f, 0x42, 0x40]);
        t0.extend(var(960));
        t0.extend_from_slice(&[0xff, 0x2f, 0]);
        // Spur 1: Note an bei 0, laufender Status „Note an, Anschlag 0“ nach 1 Viertel,
        // Programmwechsel (1 Datenbyte), Ende
        let mut t1 = vec![0, 0x90, 60, 100];
        t1.extend(var(480));
        t1.extend_from_slice(&[60, 0]);
        t1.extend_from_slice(&[0, 0xc1, 5]);
        t1.extend(var(1440));
        t1.extend_from_slice(&[0xff, 0x2f, 0]);
        let s = parse(&smf(480, &[t0, t1])).unwrap();
        assert_eq!(s.title.as_deref(), Some("Lied"));
        assert_eq!(s.events.len(), 3);
        assert!(s.events[0].is_note_on());
        assert!((s.events[1].time - 0.5).abs() < 1e-9);
        assert!(!s.events[1].is_note_on());
        assert_eq!(s.events[2].command(), 0xc0);
        // 2 Viertel bei 120 bpm (1 s) + 2 Viertel bei 60 bpm (2 s)
        assert!(
            (s.duration.as_secs_f64() - 3.0).abs() < 1e-9,
            "{:?}",
            s.duration
        );
        assert!(parse(b"MThd").is_err());
        assert!(sniff(b"MThd\0\0\0\x06"));
    }

    #[test]
    fn karaoke_title_and_rmid() {
        let mut t = vec![0, 0xff, 0x01, 6];
        t.extend_from_slice(b"@TSong");
        t.extend_from_slice(&[0, 0xff, 0x01, 3]);
        t.extend_from_slice(b"Hal");
        t.extend_from_slice(&[0, 0xff, 0x2f, 0]);
        let data = smf(96, &[t]);
        let mut riff = b"RIFF".to_vec();
        riff.extend_from_slice(&((4 + 8 + data.len()) as u32).to_le_bytes());
        riff.extend_from_slice(b"RMIDdata");
        riff.extend_from_slice(&(data.len() as u32).to_le_bytes());
        riff.extend_from_slice(&data);
        let s = parse(&riff).unwrap();
        assert_eq!(s.title.as_deref(), Some("Song"));
        assert!(s.karaoke);
        assert!(sniff(&riff));
    }
}
