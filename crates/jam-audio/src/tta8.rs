//! Eigene TTA-Dekodierung für 8 Bit (F6c, Antwort 377): `oxideav-tta` lehnt 8 Bit ab,
//! `ttaenc` schreibt es.
//!
//! **Herkunft (Rückfrage 432):** Aufbau und Stufen nachvollzogen am Quelltext des Crates
//! `oxideav-tta` 0.0.5 (MIT, crates.io) und dessen Formatbeschreibung; nicht an `libtta`
//! bzw. `ttaenc` (LGPL/GPL). Die Abweichung bei 8 Bit (Stufe B, k = 4) ist aus der Ausgabe
//! von `ttaenc` 3.4.1 abgeleitet (Blackbox: eigene WAV kodiert, Ergebnis verglichen).
//!
//! Format TTA1, Format 1: Kopf mit
//! CRC, Rahmentabelle, je Rahmen adaptiver Rice-Code → LMS-Filter (Stufe A) → festes
//! Vorhersageglied (Stufe B) → Kanal-Entkopplung rückwärts; Zustände je Rahmen neu.
//! Die Stufen arbeiten für jede Breite gleich; von der Breite hängen nur die LMS-Verschiebung
//! (10 bei 1 und 3 Byte, 9 bei 2 Byte) und Stufe B ab (`prev·(2^k−1) >> k`, k = 4 bei 8 Bit,
//! sonst 5 – für 8 Bit am Ergebnis von `ttaenc` geprüft). Der Test vergleicht mit
//! `oxideav-tta` bei 16 Bit, `make test-formats` mit `ttaenc` bei 8 Bit.

use crate::error::{AudioError, Result};

fn err(m: &str) -> AudioError {
    AudioError::Decode(format!("TTA: {m}"))
}

/// CRC-32 (IEEE, gespiegelt) wie im TTA-Kopf und am Rahmenende.
pub(crate) fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for &x in b {
        c ^= u32::from(x);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn u16_at(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes([b[p], b[p + 1]])
}

fn u32_at(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

/// Kopf und Rahmen einer TTA-Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tta {
    pub channels: u16,
    pub bits: u16,
    pub sample_rate: u32,
    pub total: u32,
    /// Samples je Kanal eines regulären Rahmens
    pub frame_len: u32,
    /// (Anfang, Länge mit CRC, Samples je Kanal)
    pub frames: Vec<(usize, usize, u32)>,
}

impl Tta {
    /// Liest Kopf und Rahmentabelle ab `at` (hinter einem ID3v2-Tag).
    pub fn parse(data: &[u8], at: usize) -> Result<Tta> {
        let h = data.get(at..at + 22).ok_or_else(|| err("Kopf gekürzt"))?;
        if &h[..4] != b"TTA1" {
            return Err(err("kein TTA1"));
        }
        if crc32(&h[..18]) != u32_at(h, 18) {
            return Err(err("Kopf-CRC falsch"));
        }
        match u16_at(h, 4) {
            1 => {}
            2 => return Err(AudioError::Unsupported("verschlüsseltes TTA".into())),
            f => return Err(AudioError::Unsupported(format!("TTA-Format {f}"))),
        }
        let channels = u16_at(h, 6);
        let bits = u16_at(h, 8);
        let sample_rate = u32_at(h, 10);
        let total = u32_at(h, 14);
        if channels == 0 || !(8..=24).contains(&bits) || sample_rate == 0 {
            return Err(err("Kopf ungültig"));
        }
        let frame_len = (u64::from(sample_rate) * 256 / 245) as u32;
        if frame_len == 0 {
            return Err(err("Kopf ungültig"));
        }
        let count = total.div_ceil(frame_len) as usize;
        let table = at + 22;
        let tlen = count.checked_mul(4).ok_or_else(|| err("Tabelle"))?;
        let t = data
            .get(table..table + tlen + 4)
            .ok_or_else(|| err("Rahmentabelle gekürzt"))?;
        if crc32(&t[..tlen]) != u32_at(t, tlen) {
            return Err(err("Tabellen-CRC falsch"));
        }
        let mut pos = table + tlen + 4;
        let mut frames = Vec::with_capacity(count);
        for k in 0..count {
            let size = u32_at(t, 4 * k) as usize;
            let n = if k + 1 == count {
                total - frame_len * (count as u32 - 1)
            } else {
                frame_len
            };
            frames.push((pos, size, n));
            pos = pos.checked_add(size).ok_or_else(|| err("Tabelle"))?;
        }
        Ok(Tta {
            channels,
            bits,
            sample_rate,
            total,
            frame_len,
            frames,
        })
    }

    /// Rahmen `k` dekodieren: verschachtelte Samples mit Vorzeichen.
    pub fn decode_frame(&self, data: &[u8], k: usize) -> Result<Vec<i32>> {
        let &(start, size, n) = self.frames.get(k).ok_or_else(|| err("Rahmen fehlt"))?;
        let f = data
            .get(start..start.saturating_add(size))
            .filter(|f| f.len() >= 4)
            .ok_or_else(|| err("Datei gekürzt"))?;
        let body = &f[..f.len() - 4];
        if crc32(body) != u32_at(f, f.len() - 4) {
            return Err(err("Rahmen-CRC falsch"));
        }
        let nch = usize::from(self.channels);
        if (n as usize).saturating_mul(nch) > body.len().saturating_mul(8) {
            return Err(err("Rahmen zu kurz"));
        }
        let shift = match self.bits.div_ceil(8) {
            2 => 9,
            _ => 10,
        };
        // Stufe B: k = 4 bei 8 Bit, sonst 5
        let kb = if self.bits <= 8 { 4 } else { 5 };
        let mut st: Vec<Chan> = (0..nch).map(|_| Chan::new(shift)).collect();
        let mut r = Bits::new(body);
        let mut out = Vec::with_capacity(n as usize * nch);
        let mut v = vec![0i32; nch];
        for _ in 0..n {
            for (c, s) in st.iter_mut().zip(v.iter_mut()) {
                let e = c.rice(&mut r)?;
                let a = c.lms(e);
                let p = c.prev.wrapping_mul((1 << kb) - 1) >> kb;
                c.prev = a.wrapping_add(p);
                *s = c.prev;
            }
            // Entkopplung rückwärts (Division schneidet zur Null ab)
            if nch > 1 {
                v[nch - 1] = v[nch - 1].wrapping_add(v[nch - 2] / 2);
                for i in (0..nch - 1).rev() {
                    v[i] = v[i + 1].wrapping_sub(v[i]);
                }
            }
            out.extend_from_slice(&v);
        }
        Ok(out)
    }
}

/// Bitleser, niedrigstes Bit zuerst.
struct Bits<'a> {
    b: &'a [u8],
    pos: usize,
    cache: u64,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(b: &'a [u8]) -> Self {
        Bits {
            b,
            pos: 0,
            cache: 0,
            count: 0,
        }
    }

    fn fill(&mut self) {
        while self.count <= 56 && self.pos < self.b.len() {
            self.cache |= u64::from(self.b[self.pos]) << self.count;
            self.pos += 1;
            self.count += 8;
        }
    }

    fn bits(&mut self, k: u32) -> Result<u32> {
        if k == 0 {
            return Ok(0);
        }
        if self.count < k {
            self.fill();
            if self.count < k {
                return Err(err("Rahmen gekürzt"));
            }
        }
        let v = (self.cache & ((1u64 << k) - 1)) as u32;
        self.cache >>= k;
        self.count -= k;
        Ok(v)
    }

    /// Einsen bis zur ersten Null zählen.
    fn unary(&mut self) -> Result<u32> {
        let mut n = 0u32;
        loop {
            if self.count == 0 {
                self.fill();
                if self.count == 0 {
                    return Err(err("Rahmen gekürzt"));
                }
            }
            let ones = self.cache.trailing_ones().min(self.count);
            if ones < self.count {
                self.cache >>= ones + 1;
                self.count -= ones + 1;
                return Ok(n + ones);
            }
            n = n.saturating_add(self.count);
            self.cache = 0;
            self.count = 0;
        }
    }
}

const DX_MAG: [i32; 4] = [1, 2, 2, 4];
const MAX_K: u32 = 31;

fn pow2(s: u32) -> u32 {
    if s >= 31 {
        0x8000_0000
    } else {
        1 << s
    }
}

/// Zustand je Kanal und Rahmen.
struct Chan {
    k0: u32,
    k1: u32,
    sum0: u32,
    sum1: u32,
    dl: [i32; 8],
    dx: [i32; 8],
    qm: [i32; 8],
    error: i32,
    shift: i32,
    prev: i32,
}

impl Chan {
    fn new(shift: i32) -> Self {
        Chan {
            k0: 10,
            k1: 10,
            sum0: 0x4000,
            sum1: 0x4000,
            dl: [0; 8],
            dx: [0; 8],
            qm: [0; 8],
            error: 0,
            shift,
            prev: 0,
        }
    }

    fn adapt(sum: &mut u32, k: &mut u32, v: u32) {
        *sum = sum.wrapping_add(v).wrapping_sub(*sum >> 4);
        if *k > 0 && *sum < pow2(*k + 4) {
            *k -= 1;
        } else if *k < MAX_K && *sum > pow2(*k + 5) {
            *k += 1;
        }
    }

    /// Ein Rice-Wert → Rest mit Vorzeichen.
    fn rice(&mut self, r: &mut Bits) -> Result<i32> {
        let u = r.unary()?;
        let (high, k, pre) = if u == 0 {
            (false, self.k0, 0)
        } else {
            (true, self.k1, u - 1)
        };
        let mut v = pre.wrapping_shl(k).wrapping_add(r.bits(k)?);
        if high {
            Self::adapt(&mut self.sum1, &mut self.k1, v);
            v = v.wrapping_add(pow2(self.k0));
        }
        Self::adapt(&mut self.sum0, &mut self.k0, v);
        Ok(if v & 1 == 1 {
            (v.wrapping_add(1) >> 1) as i32
        } else {
            -((v >> 1) as i32)
        })
    }

    /// Stufe A: Vorzeichen-LMS mit 8 Gliedern.
    fn lms(&mut self, e: i32) -> i32 {
        let sgn = (self.error > 0) as i32 - (self.error < 0) as i32;
        let mut sum = 1i32 << (self.shift - 1);
        for i in 0..8 {
            self.qm[i] = self.qm[i].wrapping_add(sgn.wrapping_mul(self.dx[i]));
            sum = sum.wrapping_add(self.dl[i].wrapping_mul(self.qm[i]));
        }
        let p = sum >> self.shift;
        self.dx.copy_within(1..5, 0);
        self.dl.copy_within(1..5, 0);
        let pre = [self.dl[4], self.dl[5], self.dl[6], self.dl[7]];
        for i in 0..4 {
            self.dx[4 + i] = if pre[i] < 0 { -DX_MAG[i] } else { DX_MAG[i] };
        }
        self.error = e;
        let s = e.wrapping_add(p);
        self.dl[7] = s;
        self.dl[6] = s.wrapping_sub(pre[3]);
        self.dl[5] = self.dl[6].wrapping_sub(pre[2]);
        self.dl[4] = self.dl[5].wrapping_sub(pre[1]);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(n: usize, ch: usize) -> Vec<i32> {
        (0..n * ch)
            .map(|i| {
                let t = (i / ch) as f64;
                let c = (i % ch) as f64;
                ((t * (0.01 + c * 0.003)).sin() * 9000.0 + ((i * 7919) % 301) as f64 - 150.0) as i32
            })
            .collect()
    }

    /// Gleiche Stufen wie `oxideav-tta` (16 Bit, 1 und 3 Kanäle, mehrere Rahmen).
    #[test]
    fn matches_reference_crate_at_16_bit() {
        for ch in [1u16, 3] {
            let pcm = signal(60_000, usize::from(ch));
            let file = oxideav_tta::encode(&pcm, ch, 16, 44_100).unwrap();
            let t = Tta::parse(&file, 0).unwrap();
            assert_eq!((t.channels, t.bits, t.total), (ch, 16, 60_000));
            assert!(t.frames.len() > 1);
            let mut got = Vec::new();
            for k in 0..t.frames.len() {
                got.extend(t.decode_frame(&file, k).unwrap());
            }
            assert_eq!(got, pcm);
        }
    }

    #[test]
    fn damaged_is_error() {
        let pcm = signal(5000, 2);
        let mut file = oxideav_tta::encode(&pcm, 2, 16, 8000).unwrap();
        assert!(Tta::parse(&file[..25], 0).is_err());
        let t = Tta::parse(&file, 0).unwrap();
        let last = file.len() - 10;
        file[last] ^= 0x55;
        assert!(t.decode_frame(&file, t.frames.len() - 1).is_err());
        file[9] = 9; // Kopf geändert → CRC
        assert!(Tta::parse(&file, 0).is_err());
    }

    #[test]
    fn crc_known_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
