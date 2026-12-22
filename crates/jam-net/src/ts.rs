//! Kleiner MPEG-TS-Demultiplexer für HLS-Radio (Y2, ISO/IEC 13818-1): PAT → PMT → erster
//! Audio-Datenstrom (ADTS-AAC `0x0F`, MPEG-Audio `0x03`/`0x04`) und ID3-Metadaten (`0x15`).
//! Ausgegeben werden die Nutzdaten der PES-Pakete hintereinander (ein ADTS- bzw.
//! MP3-Elementarstrom), Metadaten als ganze ID3-Blöcke.

/// Paketgröße.
pub const PACKET: usize = 188;

/// Audioformat des Elementarstroms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    /// ADTS-AAC
    Aac,
    /// MPEG-1/2 Audio (MP3)
    Mp3,
}

impl Codec {
    /// Dateiendung als Hinweis für den Dekoder.
    pub fn ext(self) -> &'static str {
        match self {
            Codec::Aac => "aac",
            Codec::Mp3 => "mp3",
        }
    }
}

/// Sieht `data` nach MPEG-TS aus?
pub fn is_ts(data: &[u8]) -> bool {
    data.first() == Some(&0x47) && (data.len() < PACKET + 1 || data[PACKET] == 0x47)
}

/// Zustand über Segmentgrenzen hinweg.
#[derive(Debug, Default)]
pub struct Demuxer {
    pmt_pid: Option<u16>,
    audio_pid: Option<u16>,
    id3_pid: Option<u16>,
    /// Audio-Datenstrom gefunden
    pub codec: Option<Codec>,
    /// nicht unterstützter Audiotyp in der PMT (z. B. LATM `0x11`)
    pub unsupported: Option<u8>,
    in_audio_pes: bool,
    id3: Vec<u8>,
}

/// Beginn der Nutzdaten eines PES-Pakets (nach dem Kopf).
fn pes_payload(p: &[u8]) -> Option<&[u8]> {
    if p.len() < 9 || p[..3] != [0, 0, 1] {
        return None;
    }
    let id = p[3];
    // Ströme ohne optionalen Kopf (Padding, privat 2 …)
    if matches!(id, 0xBC | 0xBE | 0xBF | 0xF0 | 0xF1 | 0xF2 | 0xF8 | 0xFF) {
        return p.get(6..);
    }
    let hl = usize::from(p[8]);
    p.get(9 + hl..)
}

/// Abschnitt einer Tabelle (PAT/PMT) nach dem Zeigerfeld.
fn section(payload: &[u8]) -> Option<&[u8]> {
    let pointer = usize::from(*payload.first()?);
    let s = payload.get(1 + pointer..)?;
    let len = usize::from(u16::from_be_bytes([*s.get(1)?, *s.get(2)?]) & 0x0FFF);
    s.get(..(3 + len).min(s.len()))
}

impl Demuxer {
    /// Nach einer Diskontinuität: Tabellen neu lesen.
    pub fn reset(&mut self) {
        *self = Demuxer::default();
    }

    /// Pakete verarbeiten: Audio-Nutzdaten an `out`, fertige ID3-Blöcke an `meta`.
    pub fn push(&mut self, data: &[u8], out: &mut Vec<u8>, meta: &mut Vec<Vec<u8>>) {
        for p in data.as_chunks::<PACKET>().0 {
            if p[0] != 0x47 {
                continue;
            }
            let pusi = p[1] & 0x40 != 0;
            let pid = u16::from_be_bytes([p[1] & 0x1F, p[2]]);
            let afc = (p[3] >> 4) & 3;
            if afc & 1 == 0 {
                continue;
            }
            let mut start = 4;
            if afc & 2 != 0 {
                start += 1 + usize::from(p[4]);
            }
            let Some(payload) = p.get(start..) else {
                continue;
            };
            if pid == 0 && pusi {
                self.read_pat(payload);
            } else if Some(pid) == self.pmt_pid && pusi {
                self.read_pmt(payload);
            } else if Some(pid) == self.audio_pid {
                if pusi {
                    self.in_audio_pes = true;
                    if let Some(es) = pes_payload(payload) {
                        out.extend_from_slice(es);
                    }
                } else if self.in_audio_pes {
                    out.extend_from_slice(payload);
                }
            } else if Some(pid) == self.id3_pid {
                if pusi {
                    self.flush_id3(meta);
                    if let Some(es) = pes_payload(payload) {
                        self.id3.extend_from_slice(es);
                    }
                } else if !self.id3.is_empty() {
                    self.id3.extend_from_slice(payload);
                }
            }
        }
    }

    /// Ende des Segments: angefangene Metadaten abschließen.
    pub fn finish(&mut self, meta: &mut Vec<Vec<u8>>) {
        self.flush_id3(meta);
    }

    fn flush_id3(&mut self, meta: &mut Vec<Vec<u8>>) {
        if !self.id3.is_empty() {
            meta.push(std::mem::take(&mut self.id3));
        }
    }

    fn read_pat(&mut self, payload: &[u8]) {
        let Some(s) = section(payload) else { return };
        if s.first() != Some(&0) || s.len() < 12 {
            return;
        }
        // Programme ab Byte 8 bis vor die CRC
        for e in s[8..s.len() - 4].as_chunks::<4>().0 {
            let program = u16::from_be_bytes([e[0], e[1]]);
            if program != 0 {
                self.pmt_pid = Some(u16::from_be_bytes([e[2] & 0x1F, e[3]]));
                return;
            }
        }
    }

    fn read_pmt(&mut self, payload: &[u8]) {
        let Some(s) = section(payload) else { return };
        if s.first() != Some(&2) || s.len() < 16 {
            return;
        }
        let info_len = usize::from(u16::from_be_bytes([s[10], s[11]]) & 0x0FFF);
        let mut i = 12 + info_len;
        let end = s.len() - 4;
        while i + 5 <= end {
            let ty = s[i];
            let pid = u16::from_be_bytes([s[i + 1] & 0x1F, s[i + 2]]);
            let es_len = usize::from(u16::from_be_bytes([s[i + 3], s[i + 4]]) & 0x0FFF);
            let codec = match ty {
                0x0F => Some(Codec::Aac),
                0x03 | 0x04 => Some(Codec::Mp3),
                _ => None,
            };
            if self.audio_pid.is_none() {
                if let Some(c) = codec {
                    self.audio_pid = Some(pid);
                    self.codec = Some(c);
                } else if matches!(ty, 0x11 | 0x1C | 0x81 | 0x87) {
                    self.unsupported = Some(ty);
                }
            }
            if ty == 0x15 && self.id3_pid.is_none() {
                self.id3_pid = Some(pid);
            }
            i += 5 + es_len;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Testmuxer: PAT, PMT (Audio-PID 0x101 mit `ty`, ID3 0x102) und PES-Pakete.
    pub(crate) fn mux(audio: &[u8], ty: u8, id3: Option<&[u8]>) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cc = [0u8; 4];
        let mut packet = |out: &mut Vec<u8>, pid: u16, pusi: bool, data: &[u8], k: usize| {
            let mut p = vec![
                0x47,
                (if pusi { 0x40 } else { 0 }) | (pid >> 8) as u8,
                pid as u8,
            ];
            let room = PACKET - 4;
            if data.len() >= room {
                p.push(0x10 | (cc[k] & 0x0F));
                p.extend_from_slice(&data[..room]);
            } else {
                // Anpassungsfeld als Füllung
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
            0u8, 0x02, 0xB0, 23, 0, 1, 0xC1, 0, 0, 0xE1, 0x01, 0xF0, 0, ty, 0xE1, 0x01, 0xF0, 0,
            0x15, 0xE1, 0x02, 0xF0, 0, 0, 0, 0, 0,
        ];
        packet(&mut out, 0x100, true, &pmt, 1);
        let pes = |id: u8, data: &[u8]| {
            let mut v = vec![0, 0, 1, id, 0, 0, 0x80, 0x80, 5, 0x21, 0, 1, 0, 1];
            v.extend_from_slice(data);
            v
        };
        if let Some(m) = id3 {
            let d = pes(0xBD, m);
            let mut pos = 0;
            let mut first = true;
            while pos < d.len() {
                pos += packet(&mut out, 0x102, first, &d[pos..], 3);
                first = false;
            }
        }
        // Audio in PES zu je 2000 Bytes
        for chunk in audio.chunks(2000) {
            let d = pes(0xC0, chunk);
            let mut pos = 0;
            let mut first = true;
            while pos < d.len() {
                pos += packet(&mut out, 0x101, first, &d[pos..], 2);
                first = false;
            }
        }
        out
    }

    #[test]
    fn demux_audio_and_id3() {
        let audio: Vec<u8> = (0..7000u32).map(|i| (i * 7 % 251) as u8).collect();
        let ts = mux(&audio, 0x0F, Some(b"ID3-Block"));
        assert!(is_ts(&ts));
        let mut d = Demuxer::default();
        let (mut out, mut meta) = (Vec::new(), Vec::new());
        // in ungeraden Stücken? Nein: Segmente kommen ganz; zwei Hälften auf Paketgrenze
        let half = ts.len() / PACKET / 2 * PACKET;
        d.push(&ts[..half], &mut out, &mut meta);
        d.push(&ts[half..], &mut out, &mut meta);
        d.finish(&mut meta);
        assert_eq!(d.codec, Some(Codec::Aac));
        assert_eq!(out, audio);
        assert_eq!(meta, vec![b"ID3-Block".to_vec()]);
        let mut d = Demuxer::default();
        d.push(&mux(&audio, 0x11, None), &mut out, &mut meta);
        assert_eq!((d.codec, d.unsupported), (None, Some(0x11)));
    }
}
