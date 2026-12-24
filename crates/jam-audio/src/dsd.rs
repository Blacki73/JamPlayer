//! DSD → PCM (F4): DSF und DSDIFF, eigene Umsetzung (Rückfrage 391); DST-komprimiertes
//! DSDIFF seit H5 über `dsd-dst` (Rückfrage 448: Rahmen zu 1/75 s, unabhängig voneinander,
//! daher Spulen ohne Vorlauf; der zuletzt dekodierte Rahmen bleibt zwischengespeichert).
//!
//! **Wandlung:** linearphasiger FIR-Tiefpass (Fensterverfahren mit Kaiser-Fenster, 110 dB
//! Sperrdämpfung) direkt auf dem 1-Bit-Strom, berechnet nur an jedem D-ten Sample
//! (Dezimation, D = DSD-Rate / Zielrate, z. B. 32 für DSD64 → 88,2 kHz). Je 8 Taps werden zu
//! einer Tabelle über alle 256 Bytewerte zusammengefasst, eine Ausgabe kostet so eine
//! Tabellensuche je Byte Filterlänge. Durchlass bis 0,227 × Zielrate (20 kHz bei 88,2 kHz,
//! 40 kHz bei 176,4 kHz), Sperrbereich ab der halben Zielrate.
//!
//! **Pegel (−6-dB-Konvention):** Ein Bit 1 zählt +1, ein Bit 0 −1, der Tiefpass hat die
//! Gleichverstärkung 1. Volle Modulation (100 %) entspräche also 0 dBFS PCM. Der
//! SACD-Referenzpegel „0 dB SACD“ ist 50 % Modulation und erscheint daher mit −6,02 dBFS; es
//! wird nicht angehoben, Überpegel der DSD-Aufnahme (bis +6 dB SACD) übersteuern nicht.
//! Mit der Einstellung „DSD +6 dB“ (F6c, Antwort 392) wird verdoppelt; oberhalb von
//! [`KNEE`] (−0,9 dBFS) begrenzt eine weiche Kennlinie je Sample ([`boost`]) auf [`CEIL`]. Sie
//! ist zustandslos, Spulen bleibt sample-genau.
//!
//! **Zeit:** Die Verzögerung des Filters wird ausgeglichen (Ausgabe m liegt bei DSD-Sample
//! m × D); vor dem Anfang und hinter dem Ende wird das Ruhemuster `0x69` angenommen. Spulen
//! ist sample-genau (die Ausgabe hängt nur von den Bytes im Filterfenster ab).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use jam_tags::dsd::{Container, DsdFile};

use crate::error::{AudioError, Result};
use crate::formats::DsdRate;

/// Beginn der Begrenzung bei „+6 dB“.
pub const KNEE: f32 = 0.9;
/// Obergrenze der Begrenzung (−0,01 dBFS).
pub const CEIL: f32 = 0.999;

/// „+6 dB“: verdoppeln, oberhalb von [`KNEE`] weich begrenzen (stetig, Steigung 1 am Knick,
/// Grenzwert [`CEIL`]).
pub fn boost(x: f32) -> f32 {
    let y = 2.0 * x;
    let a = y.abs();
    if a <= KNEE {
        y
    } else {
        let room = CEIL - KNEE;
        (KNEE + room * ((a - KNEE) / room).tanh()).copysign(y)
    }
}

/// Ruhemuster (gleich viele Einsen und Nullen).
const IDLE: u8 = 0x69;
/// Ausgabe-Frames je `decode_next`.
const CHUNK: u64 = 2048;

/// Modifizierte Besselfunktion I0 (Reihe).
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    let q = x * x / 4.0;
    for k in 1..200 {
        term *= q / (k * k) as f64;
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// Tiefpass für `dsd_rate` → `out_rate`; Länge ein Vielfaches von 16 (gerade Byteanzahl), der
/// letzte Tap ist 0, damit die Mitte genau auf einem Sample liegt (Index (n − 2) / 2).
pub(crate) fn design(dsd_rate: u32, out_rate: u32) -> Vec<f64> {
    let atten = 110.0;
    let beta = 0.1102 * (atten - 8.7);
    let fs = f64::from(dsd_rate);
    let pass = 0.2268 * f64::from(out_rate);
    let stop = 0.5 * f64::from(out_rate);
    let delta = (stop - pass) / fs;
    let n = ((atten - 7.95) / (2.285 * std::f64::consts::TAU * delta)).ceil() as usize + 1;
    let n = n.div_ceil(16) * 16;
    let fc = (pass + stop) / 2.0 / fs;
    let mid = (n - 2) as f64 / 2.0;
    let i0b = bessel_i0(beta);
    let mut h: Vec<f64> = (0..n)
        .map(|k| {
            let t = k as f64 - mid;
            let x = 2.0 * std::f64::consts::PI * fc * t;
            let sinc = if t == 0.0 { 1.0 } else { x.sin() / x };
            if k == n - 1 {
                return 0.0;
            }
            let r = t / mid;
            let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0b;
            2.0 * fc * sinc * w
        })
        .collect();
    let sum: f64 = h.iter().sum();
    h.iter_mut().for_each(|v| *v /= sum);
    h
}

/// Tabellen je Byte: `t[j][b]` = Beitrag des Bytes `b`, das `j` Bytes vor dem neuesten liegt
/// (Bits MSB zuerst, das niedrigste Bit ist das jüngste Sample).
fn tables(h: &[f64]) -> Vec<[f32; 256]> {
    (0..h.len() / 8)
        .map(|j| {
            let mut t = [0f32; 256];
            for (b, v) in t.iter_mut().enumerate() {
                let s: f64 = (0..8)
                    .map(|i| {
                        if (b >> i) & 1 == 1 {
                            h[8 * j + i]
                        } else {
                            -h[8 * j + i]
                        }
                    })
                    .sum();
                *v = s as f32;
            }
            t
        })
        .collect()
}

/// Geöffnete DSD-Datei.
pub struct Dsd {
    file: File,
    d: DsdFile,
    /// Ausgaberate (Hz).
    pub rate: u32,
    ch: usize,
    /// Bytes je Ausgabe-Frame (D / 8).
    step: u64,
    /// Filterlänge in Bytes.
    len: usize,
    /// Versatz des neuesten Bytes im Fenster (Ausgleich der Filterverzögerung).
    delay: u64,
    tables: Vec<[f32; 256]>,
    bytes_per_ch: u64,
    /// Ausgabe-Frames gesamt.
    pub frames: u64,
    pos: u64,
    reverse: [u8; 256],
    /// Lesepuffer je Kanal.
    buf: Vec<Vec<u8>>,
    raw: Vec<u8>,
    /// „+6 dB“ mit Begrenzer
    boost: bool,
    /// DST-komprimiert (H5)
    dst: Option<Box<Dst>>,
}

/// DST-Rahmen einer DSDIFF-Datei.
struct Dst {
    /// Lage und Länge jedes `DSTF`-Rumpfs
    index: Vec<(u64, u32)>,
    dec: dsd_dst::Decoder,
    /// zuletzt dekodierter Rahmen und seine Bytes (verschachtelt, MSB zuerst)
    cached: Option<usize>,
    frame: Vec<u8>,
    raw: Vec<u8>,
}

impl Dst {
    /// Rahmenindex aus dem `DST `-Chunk (`data_offset`, `data_len`).
    fn open(file: &mut File, d: &DsdFile) -> Result<Dst> {
        let dec = dsd_dst::Decoder::new(d.rate, usize::from(d.channels))
            .map_err(|e| AudioError::Unsupported(format!("DST: {e}")))?;
        // großzügige Obergrenze je Rahmen (unkomprimiert + Kopf)
        let max = dec.frame_bytes() as u64 * 2 + 1024;
        let mut index = Vec::new();
        let (mut pos, end) = (d.data_offset, d.data_offset + d.data_len);
        let mut head = [0u8; 12];
        while pos + 12 <= end {
            file.seek(SeekFrom::Start(pos))?;
            if file.read_exact(&mut head).is_err() {
                break;
            }
            let len = u64::from_be_bytes(head[4..12].try_into().unwrap_or([0; 8]));
            if pos + 12 + len > end {
                break;
            }
            if &head[..4] == b"DSTF" {
                if len == 0 || len > max {
                    return Err(AudioError::Decode(
                        "DST: Rahmen mit ungültiger Länge".into(),
                    ));
                }
                index.push((pos + 12, len as u32));
            }
            pos += 12 + len + (len & 1);
        }
        if index.is_empty() {
            return Err(AudioError::Decode("DST: keine Rahmen".into()));
        }
        Ok(Dst {
            frame: vec![IDLE; dec.frame_bytes()],
            index,
            dec,
            cached: None,
            raw: Vec::new(),
        })
    }

    /// Rahmen `k` in `self.frame`.
    fn load(&mut self, file: &mut File, k: usize) -> Result<()> {
        if self.cached == Some(k) {
            return Ok(());
        }
        self.cached = None;
        let (pos, len) = self.index[k];
        self.raw.resize(len as usize, 0);
        file.seek(SeekFrom::Start(pos))?;
        file.read_exact(&mut self.raw)?;
        self.dec
            .decode(&self.raw, &mut self.frame)
            .map_err(|e| AudioError::Decode(format!("DST-Rahmen {k}: {e}")))?;
        self.cached = Some(k);
        Ok(())
    }
}

impl Dsd {
    /// Öffnet `path` mit der Zielrate aus den Einstellungen.
    pub fn open(path: &Path, rate: DsdRate) -> Result<Dsd> {
        let d = jam_tags::dsd::parse(path).map_err(|e| AudioError::Decode(format!("DSD: {e}")))?;
        let mut file = File::open(path)?;
        let dst = if d.dst {
            Some(Box::new(Dst::open(&mut file, &d)?))
        } else {
            None
        };
        let base = if d.rate.is_multiple_of(44_100) {
            44_100
        } else {
            48_000
        };
        let out = base * rate.factor();
        if !d.rate.is_multiple_of(out) || !(d.rate / out).is_multiple_of(8) {
            return Err(AudioError::Unsupported(format!("DSD-Rate {} Hz", d.rate)));
        }
        let step = u64::from(d.rate / out / 8);
        let h = design(d.rate, out);
        let tables = tables(&h);
        let len = tables.len();
        let mut reverse = [0u8; 256];
        for (b, r) in reverse.iter_mut().enumerate() {
            *r = if d.lsb_first {
                (b as u8).reverse_bits()
            } else {
                b as u8
            };
        }
        let bytes_per_ch = match &dst {
            // DST: Rahmen × Bytes je Rahmen, höchstens die erklärte Länge
            Some(t) => {
                let all = t.index.len() as u64 * t.dec.bytes_per_channel() as u64;
                if d.frames > 0 {
                    all.min(d.frames.div_ceil(8))
                } else {
                    all
                }
            }
            None => d.bytes_per_channel().min(d.frames.div_ceil(8)),
        };
        let frames = (bytes_per_ch * 8).div_ceil(step * 8);
        Ok(Dsd {
            file,
            rate: out,
            ch: usize::from(d.channels),
            step,
            len,
            // Filtermitte auf Bit m·D: neuestes Byte m·step + L/2 − 1
            delay: (len / 2 - 1) as u64,
            tables,
            bytes_per_ch,
            frames,
            pos: 0,
            reverse,
            buf: vec![Vec::new(); usize::from(d.channels)],
            raw: Vec::new(),
            boost: crate::formats::options().dsd_boost,
            dst,
            d,
        })
    }

    /// „+6 dB“ ein- oder ausschalten (sonst aus den Einstellungen beim Öffnen).
    pub fn set_boost(&mut self, on: bool) {
        self.boost = on;
    }

    pub fn channels(&self) -> u16 {
        self.ch as u16
    }

    pub fn channel_mask(&self) -> Option<u32> {
        self.d.channel_mask()
    }

    /// Lautsprecher je Kanal in Dateireihenfolge (WAVE-Bit).
    pub fn speakers(&self) -> &[u32] {
        &self.d.speakers
    }

    /// DSD-Rate der Datei (Hz).
    pub fn dsd_rate(&self) -> u32 {
        self.d.rate
    }

    /// Datenbytes je Kanal (ohne Auffüllung am Ende).
    pub fn bytes_per_channel(&self) -> u64 {
        self.bytes_per_ch
    }

    /// Rohbytes `first..first + n` je Kanal, MSB zuerst (älteste Bit oben); vor dem Anfang und
    /// hinter dem Ende Ruhemuster `0x69`. Für DoP (H5).
    pub fn raw(&mut self, first: u64, n: usize) -> Result<&[Vec<u8>]> {
        self.fill(first as i64, n)?;
        Ok(&self.buf)
    }

    /// Bytes `first..first + n` je Kanal in `self.buf` (MSB zuerst); außerhalb Ruhemuster.
    fn fill(&mut self, first: i64, n: usize) -> Result<()> {
        for b in &mut self.buf {
            b.clear();
            b.resize(n, IDLE);
        }
        let avail = self.bytes_per_ch as i64;
        let lo = first.max(0);
        let hi = (first + n as i64).min(avail);
        if lo >= hi {
            return Ok(());
        }
        let (lo, hi) = (lo as u64, hi as u64);
        let ch = self.ch as u64;
        let off = (lo as i64 - first) as usize;
        if let Some(t) = self.dst.as_mut() {
            let bpf = t.dec.bytes_per_channel() as u64;
            for q in lo..hi {
                t.load(&mut self.file, (q / bpf) as usize)?;
                let at = ((q % bpf) * ch) as usize;
                for c in 0..self.ch {
                    self.buf[c][off + (q - lo) as usize] = t.frame[at + c];
                }
            }
            return Ok(());
        }
        match self.d.container {
            Container::Dff => {
                let count = ((hi - lo) * ch) as usize;
                self.raw.resize(count, IDLE);
                self.file
                    .seek(SeekFrom::Start(self.d.data_offset + lo * ch))?;
                read_full(&mut self.file, &mut self.raw)?;
                for (k, frame) in self.raw.chunks_exact(self.ch).enumerate() {
                    for (c, &b) in frame.iter().enumerate() {
                        self.buf[c][off + k] = self.reverse[usize::from(b)];
                    }
                }
            }
            Container::Dsf => {
                let blk = u64::from(self.d.block);
                let (g0, g1) = (lo / blk, (hi - 1) / blk);
                let count = ((g1 - g0 + 1) * blk * ch) as usize;
                self.raw.resize(count, IDLE);
                self.file
                    .seek(SeekFrom::Start(self.d.data_offset + g0 * blk * ch))?;
                read_full(&mut self.file, &mut self.raw)?;
                for q in lo..hi {
                    let g = q / blk - g0;
                    let within = q % blk;
                    for c in 0..self.ch {
                        let i = ((g * ch + c as u64) * blk + within) as usize;
                        self.buf[c][off + (q - lo) as usize] =
                            self.reverse[usize::from(self.raw[i])];
                    }
                }
            }
        }
        Ok(())
    }

    /// Hängt bis zu [`CHUNK`] Frames an `out` an; `Ok(false)` am Ende.
    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.pos >= self.frames {
            return Ok(false);
        }
        let n = CHUNK.min(self.frames - self.pos);
        // neuestes Byte für Frame m: m·step + delay; Fenster reicht len − 1 Bytes zurück
        let first = (self.pos * self.step + self.delay) as i64 - (self.len as i64 - 1);
        let count = ((n - 1) * self.step) as usize + self.len;
        self.fill(first, count)?;
        let base = out.len();
        out.resize(base + n as usize * self.ch, 0.0);
        for c in 0..self.ch {
            let b = &self.buf[c];
            for k in 0..n as usize {
                let newest = k * self.step as usize + self.len - 1;
                let mut acc = 0f32;
                for (j, t) in self.tables.iter().enumerate() {
                    acc += t[usize::from(b[newest - j])];
                }
                out[base + k * self.ch + c] = if self.boost { boost(acc) } else { acc };
            }
        }
        self.pos += n;
        Ok(true)
    }

    /// Springt zu Ausgabe-Frame `frame` (sample-genau).
    pub fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        self.pos = frame.min(self.frames);
        Ok(self.pos)
    }
}

/// Liest so viel wie möglich; der Rest bleibt unverändert (Ruhemuster).
fn read_full(f: &mut File, buf: &mut [u8]) -> std::io::Result<()> {
    let mut done = 0;
    while done < buf.len() {
        match f.read(&mut buf[done..])? {
            0 => break,
            n => done += n,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// „+6 dB“: unterhalb des Knicks genau doppelt, darüber stetig und unter 1.
    #[test]
    fn boost_curve() {
        assert_eq!(boost(0.25), 0.5);
        assert_eq!(boost(-0.45), -0.9);
        assert!((boost(0.4501) - 0.9002).abs() < 1e-4);
        let mut last = 0.0;
        for k in 0..=2000 {
            let y = boost(k as f32 / 1000.0);
            assert!(y >= last && y <= CEIL, "{k}: {y}");
            last = y;
        }
        assert_eq!(boost(-0.8), -boost(0.8));
    }

    #[test]
    fn filter_passes_and_stops() {
        let h = design(2_822_400, 88_200);
        assert_eq!(h.len() % 16, 0);
        let resp = |f: f64| {
            let w = std::f64::consts::TAU * f / 2_822_400.0;
            let (re, im) = h.iter().enumerate().fold((0.0, 0.0), |(r, i), (k, v)| {
                (r + v * (w * k as f64).cos(), i - v * (w * k as f64).sin())
            });
            20.0 * (re * re + im * im).sqrt().log10()
        };
        assert!(resp(0.0).abs() < 1e-9);
        assert!(resp(20_000.0).abs() < 0.01, "{}", resp(20_000.0));
        for f in [44_100.0, 60_000.0, 100_000.0, 400_000.0] {
            assert!(resp(f) < -100.0, "{f}: {}", resp(f));
        }
    }

    #[test]
    fn table_matches_taps() {
        let h: Vec<f64> = (0..16).map(|k| k as f64).collect();
        let t = tables(&h);
        // Byte 0b0000_0001: jüngstes Sample (+h[0]) positiv, die übrigen negativ
        let want: f64 = h[0] - h[1..8].iter().sum::<f64>();
        assert!((f64::from(t[0][1]) - want).abs() < 1e-4);
        assert!((f64::from(t[1][0xff]) - h[8..16].iter().sum::<f64>()).abs() < 1e-4);
    }
}
