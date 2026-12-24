//! Verlustbehaftete Formate neben symphonia (F3, Rückfragen 383–385): Musepack SV8
//! (`musepack-rs`), AC-3/E-AC-3 (`oxideav-ac3`) und DTS-Kern (`oxideav-dts`).
//!
//! - **Musepack:** Strom aus der Datei (nicht ganz im Speicher). Der Dekoder der Crate ist
//!   nicht `Send`; er läuft deshalb in einem eigenen Thread, der Blöcke über einen Kanal
//!   liefert. Gapless über die Längenangaben des Stroms; Spulen sample-genau (neu öffnen und
//!   bis zum Ziel dekodieren, die Crate ist dafür schnell genug).
//! - **AC-3/E-AC-3, DTS:** rohe Elementarströme (auch DTS in WAV). Die Datei wird beim Öffnen
//!   gelesen und ihre Rahmen über [`jam_tags::elementary`] erfasst; Spulen sample-genau ab
//!   einem Rahmen vor dem Ziel (Überlappung der Filterbank). Die Formate kennen keine
//!   Angabe zu Vor- und Nachlauf; ausgegeben wird alles (wie bei anderen Dekodern).
//! - Spuren dieser Codecs in Matroska/MP4 dekodiert [`FrameDecoder`] im symphonia-Zweig
//!   (`decoder.rs`).

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use jam_tags::elementary::{self, Stream, StreamKind};

use crate::error::{AudioError, Result};

/// Erkanntes Format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Musepack,
    Ac3,
    Eac3,
    Dts,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Musepack => "Musepack",
            Kind::Ac3 => StreamKind::Ac3.name(),
            Kind::Eac3 => StreamKind::Eac3.name(),
            Kind::Dts => StreamKind::Dts.name(),
        }
    }

    fn from_stream(k: StreamKind) -> Kind {
        match k {
            StreamKind::Ac3 => Kind::Ac3,
            StreamKind::Eac3 => Kind::Eac3,
            StreamKind::Dts => Kind::Dts,
        }
    }
}

/// Länge eines ID3v2-Tags am Anfang (0 ohne).
fn id3v2_len(head: &[u8]) -> usize {
    if head.len() >= 10 && &head[..3] == b"ID3" {
        let size = head[6..10]
            .iter()
            .fold(0usize, |a, &b| (a << 7) | usize::from(b & 0x7f));
        let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
        10 + size + footer
    } else {
        0
    }
}

/// Musepack-Kennung: `MPCK` (SV8) oder `MP+` (SV7, seit H5).
fn mpc_magic(path: &Path) -> Option<(u64, bool)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 10];
    let n = f.read(&mut head).ok()?;
    let skip = if n == head.len() {
        id3v2_len(&head) as u64
    } else {
        0
    };
    let mut m = [0u8; 4];
    f.seek(SeekFrom::Start(skip)).ok()?;
    f.read_exact(&mut m).ok()?;
    match &m {
        b"MPCK" => Some((skip, true)),
        [b'M', b'P', b'+', _] => Some((skip, false)),
        _ => None,
    }
}

/// Format der Datei `path` an der Kennung (nicht an der Endung).
pub fn sniff_file(path: &Path) -> Option<Kind> {
    if mpc_magic(path).is_some() {
        return Some(Kind::Musepack);
    }
    elementary::sniff_file(path).map(Kind::from_stream)
}

/// Technische Daten des Stroms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFormat {
    pub kind: Kind,
    pub sample_rate: u32,
    pub channels: u16,
    /// Frames insgesamt
    pub frames: u64,
    /// WAVE-Lautsprechermaske, falls bekannt
    pub channel_mask: Option<u32>,
    /// mittlere Bitrate (bit/s)
    pub bitrate: Option<u32>,
    /// DTS in einer WAV-Datei
    pub in_wav: bool,
    /// Musepack: ReplayGain aus dem Stromkopf (Titel, Album in dB; Spitzen linear)
    pub stream_gain: Option<StreamGain>,
}

/// ReplayGain-Angaben im Musepack-Kopf (`mpcgain`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamGain {
    pub title_db: Option<f32>,
    pub album_db: Option<f32>,
    pub title_peak: Option<f32>,
    pub album_peak: Option<f32>,
}

impl Eq for StreamGain {}

/// ReplayGain im SV7-Kopf (Antwort 445): Verstärkung vorzeichenbehaftet in 1/100 dB, Spitze
/// als größter Abtastwert auf 16-Bit-Skala; 0 = nicht gesetzt. Entspricht der SV8-Angabe nach
/// Umrechnung (`MPC_GAIN_REF − g8/256 = g7/100`, `10^(p8/5120) = p7`).
fn sv7_stream_gain(h: &oxideav_musepack::sv7_header::Sv7HeaderFields) -> Option<StreamGain> {
    let gain = |v: u16| (v != 0).then(|| f32::from(v as i16) / 100.0);
    let peak = |v: u16| (v != 0).then(|| f32::from(v) / 32768.0);
    Some(StreamGain {
        title_db: gain(h.title_gain),
        album_db: gain(h.album_gain),
        title_peak: peak(h.title_peak),
        album_peak: peak(h.album_peak),
    })
    .filter(|g| g.title_db.is_some() || g.album_db.is_some())
}

fn dec<E: std::fmt::Display>(e: E) -> AudioError {
    AudioError::Decode(e.to_string())
}

/// Codec einer Rahmenfolge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Codec {
    /// AC-3 und E-AC-3
    Ac3,
    Dts,
}

/// Dekodiert AC-3/E-AC-3- bzw. DTS-Rahmen (auch aus Matroska/MP4) in verschachtelte `f32`
/// in WAVE-Kanalreihenfolge.
pub(crate) struct FrameDecoder {
    codec: Codec,
    dec: Box<dyn oxideav_core::Decoder>,
    /// erwartete Kanalzahl (0: noch offen)
    channels: usize,
    /// DTS: Lautsprecher je Ausgabekanal des Dekoders (Stromreihenfolge)
    dts_order: Option<Vec<u8>>,
}

impl FrameDecoder {
    pub(crate) fn new(codec: Codec) -> Result<FrameDecoder> {
        use oxideav_core::{CodecId, CodecParameters, SampleFormat};
        let dec = match codec {
            Codec::Ac3 => {
                // E-AC-3-Dekoder: liest auch AC-3 (bsid ≤ 10) und fasst Teilströme zusammen
                let mut p = CodecParameters::audio(CodecId::new(oxideav_ac3::CODEC_ID_STR_EAC3));
                p.sample_format = Some(SampleFormat::F32);
                oxideav_ac3::decoder::make_eac3_decoder(&p)
            }
            Codec::Dts => {
                let p = CodecParameters::audio(CodecId::new(oxideav_dts::CODEC_ID_STR));
                oxideav_dts::make_decoder(&p)
            }
        }
        .map_err(dec)?;
        Ok(FrameDecoder {
            codec,
            dec,
            channels: 0,
            dts_order: None,
        })
    }

    /// Kanalzahl der Ausgabe festlegen (sonst gilt die des ersten Rahmens).
    pub(crate) fn expect_channels(&mut self, ch: usize) {
        self.channels = ch;
    }

    /// Einen Rahmen dekodieren; hängt fertige Samples an `out` an (bei E-AC-3 ggf. erst mit
    /// dem nächsten Rahmen).
    pub(crate) fn push(&mut self, frame: &[u8], out: &mut Vec<f32>) -> Result<()> {
        if self.codec == Codec::Dts {
            if let Some(o) = dts_speakers(frame) {
                self.dts_order = Some(o);
            }
        }
        let pk =
            oxideav_core::Packet::new(0, oxideav_core::TimeBase::new(1, 48_000), frame.to_vec());
        self.dec.send_packet(&pk).map_err(dec)?;
        self.drain(out)
    }

    /// Ende: zurückgehaltene Rahmen ausgeben.
    pub(crate) fn finish(&mut self, out: &mut Vec<f32>) -> Result<()> {
        self.dec.flush().map_err(dec)?;
        self.drain(out)
    }

    /// Zustand verwerfen (vor dem Dekodieren an anderer Stelle).
    pub(crate) fn reset(&mut self) {
        let _ = self.dec.reset();
    }

    fn drain(&mut self, out: &mut Vec<f32>) -> Result<()> {
        loop {
            match self.dec.receive_frame() {
                Ok(oxideav_core::Frame::Audio(af)) => self.append(&af, out)?,
                Ok(_) => {}
                Err(oxideav_core::Error::NeedMore | oxideav_core::Error::Eof) => return Ok(()),
                Err(e) => return Err(dec(e)),
            }
        }
    }

    fn append(&mut self, af: &oxideav_core::AudioFrame, out: &mut Vec<f32>) -> Result<()> {
        let n = af.samples as usize;
        if n == 0 {
            return Ok(());
        }
        match self.codec {
            Codec::Ac3 => {
                // F32 verschachtelt, schon in WAVE-Reihenfolge
                let plane = af.data.first().map(Vec::as_slice).unwrap_or(&[]);
                let ch = plane.len() / 4 / n;
                self.check_channels(ch)?;
                out.extend(
                    plane.as_chunks::<4>().0[..n * ch]
                        .iter()
                        .map(|&b| f32::from_le_bytes(b)),
                );
            }
            Codec::Dts => {
                // S32 planar in Stromreihenfolge (LFE zuletzt) → WAVE-Reihenfolge
                let ch = af.data.len();
                self.check_channels(ch)?;
                let perm = wave_permutation(self.dts_order.as_deref(), ch);
                let scale = 1.0 / 2_147_483_648.0f32;
                let planes: Vec<&[[u8; 4]]> =
                    af.data.iter().map(|p| p.as_chunks::<4>().0).collect();
                if planes.iter().any(|p| p.len() < n) {
                    return Err(AudioError::Decode("DTS: Kanal zu kurz".into()));
                }
                let start = out.len();
                out.resize(start + n * ch, 0.0);
                for (k, &src) in perm.iter().enumerate() {
                    for (j, &s) in planes[src][..n].iter().enumerate() {
                        out[start + j * ch + k] = i32::from_le_bytes(s) as f32 * scale;
                    }
                }
            }
        }
        Ok(())
    }

    fn check_channels(&mut self, ch: usize) -> Result<()> {
        if self.channels == 0 {
            self.channels = ch;
        }
        if ch != self.channels || ch == 0 {
            return Err(AudioError::Unsupported(
                "Kanalzahl ändert sich innerhalb der Datei".into(),
            ));
        }
        Ok(())
    }
}

/// Lautsprecher des DTS-Rahmens in Stromreihenfolge.
fn dts_speakers(frame: &[u8]) -> Option<Vec<u8>> {
    let h = elementary::parse_dts(frame)?;
    // Maske → Reihenfolge nach Tabelle 5-4 rekonstruieren: über die bekannten AMODE-Werte
    (0..=9u8)
        .flat_map(|a| [(a, false), (a, true)])
        .filter_map(|(a, l)| elementary::dts_order(a, l))
        .find(|o| o.iter().fold(0u32, |m, &b| m | 1 << b) == h.channel_mask)
}

/// Quellkanal je Ausgabekanal: sortiert nach WAVE-Bit (ohne Angabe: unverändert).
fn wave_permutation(order: Option<&[u8]>, ch: usize) -> Vec<usize> {
    match order {
        Some(o) if o.len() == ch => {
            let mut idx: Vec<usize> = (0..ch).collect();
            idx.sort_by_key(|&i| o[i]);
            idx
        }
        _ => (0..ch).collect(),
    }
}

/// Zugriffseinheit eines Elementarstroms: Rahmen ab `first` bis vor den nächsten Anfang.
struct Unit {
    first: usize,
    /// erstes Sample der Einheit
    start: u64,
}

enum Source {
    Frames {
        data: Vec<u8>,
        stream: Stream,
        units: Vec<Unit>,
        dec: FrameDecoder,
        /// nächste zu dekodierende Einheit
        next: usize,
        ended: bool,
    },
    Mpc(MpcWorker),
    /// Musepack SV7 (H5)
    Mpc7(Box<crate::mpc7::Sv7>),
}

/// Dekoder für eine Datei in einem der Formate.
pub struct Lossy {
    src: Source,
    pub format: StreamFormat,
    /// nächstes auszugebendes Frame
    pos: u64,
    /// vor der Ausgabe noch zu verwerfende Frames (nach dem Spulen)
    skip: u64,
    buf: Vec<f32>,
}

impl Lossy {
    /// Öffnet `path` (Format `kind`, siehe [`sniff_file`]).
    pub fn open(path: &Path, kind: Kind) -> Result<Lossy> {
        match kind {
            Kind::Musepack => Self::musepack(path),
            _ => Self::elementary(path),
        }
    }

    fn elementary(path: &Path) -> Result<Lossy> {
        let (data, stream) = elementary::read_file(path)?
            .ok_or_else(|| AudioError::Decode("kein AC-3/DTS-Strom".into()))?;
        let codec = match stream.kind {
            StreamKind::Dts => Codec::Dts,
            _ => Codec::Ac3,
        };
        let mut units = Vec::new();
        let mut start = 0u64;
        for (i, f) in stream.frames.iter().enumerate() {
            if f.header.unit_start {
                units.push(Unit { first: i, start });
                start += u64::from(f.header.samples);
            }
        }
        let channels = stream.channels();
        if channels == 0 || stream.sample_rate == 0 || units.is_empty() {
            return Err(AudioError::Unsupported(format!(
                "{}: Kanalbelegung nicht unterstützt",
                stream.kind.name()
            )));
        }
        let format = StreamFormat {
            kind: Kind::from_stream(stream.kind),
            sample_rate: stream.sample_rate,
            channels: channels as u16,
            frames: stream.total_samples,
            channel_mask: Some(stream.channel_mask),
            bitrate: stream.bitrate(),
            in_wav: stream.in_wav,
            stream_gain: None,
        };
        let mut dec = FrameDecoder::new(codec)?;
        dec.expect_channels(channels as usize);
        let mut me = Lossy {
            src: Source::Frames {
                data,
                stream,
                units,
                dec,
                next: 0,
                ended: false,
            },
            format,
            pos: 0,
            skip: 0,
            buf: Vec::new(),
        };
        // erste Einheit probeweise: Fehler (Kanalbelegung, kaputter Anfang) beim Öffnen melden
        let mut first = Vec::new();
        me.decode_more(&mut first)?;
        me.buf = first;
        Ok(me)
    }

    fn musepack(path: &Path) -> Result<Lossy> {
        let (offset, sv8) =
            mpc_magic(path).ok_or_else(|| AudioError::Decode("keine Musepack-Kennung".into()))?;
        if !sv8 {
            return Lossy::musepack7(path, offset);
        }
        let (worker, info) = MpcWorker::start(path.to_path_buf(), offset, 0)?;
        let gain = |v: u16| (v != 0).then(|| MPC_GAIN_REF - f32::from(v) / 256.0);
        let peak = |v: u16| (v != 0).then(|| 10f32.powf(f32::from(v) / (20.0 * 256.0)) / 32768.0);
        let stream_gain = StreamGain {
            title_db: gain(info.gain_title),
            album_db: gain(info.gain_album),
            title_peak: peak(info.peak_title),
            album_peak: peak(info.peak_album),
        };
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let frames = info.length_samples();
        let bitrate = (frames > 0 && info.sample_rate > 0).then(|| {
            (size.saturating_sub(offset) as f64 * 8.0 * f64::from(info.sample_rate) / frames as f64)
                .round() as u32
        });
        let format = StreamFormat {
            kind: Kind::Musepack,
            sample_rate: info.sample_rate,
            channels: u16::from(info.channels),
            frames,
            channel_mask: None,
            bitrate,
            in_wav: false,
            stream_gain: Some(stream_gain).filter(|g| g.title_db.is_some() || g.album_db.is_some()),
        };
        if format.sample_rate == 0 || format.channels == 0 {
            return Err(AudioError::Decode("Musepack: ungültiger Kopf".into()));
        }
        Ok(Lossy {
            src: Source::Mpc(worker),
            format,
            pos: 0,
            skip: 0,
            buf: Vec::new(),
        })
    }

    /// Musepack SV7 (H5): ganze Datei im Speicher, Dekodierung je Rahmen.
    fn musepack7(path: &Path, offset: u64) -> Result<Lossy> {
        let size = std::fs::metadata(path).map_err(AudioError::Io)?.len();
        if size > crate::mpc7::MAX_FILE {
            return Err(AudioError::Decode("Musepack SV7: Datei zu groß".into()));
        }
        let bytes = std::fs::read(path).map_err(AudioError::Io)?;
        let d = crate::mpc7::Sv7::new(bytes.get(offset as usize..).unwrap_or_default())?;
        let frames = d.total();
        let rate = d.sample_rate();
        let bitrate = (frames > 0).then(|| {
            (size.saturating_sub(offset) as f64 * 8.0 * f64::from(rate) / frames as f64).round()
                as u32
        });
        Ok(Lossy {
            format: StreamFormat {
                kind: Kind::Musepack,
                sample_rate: rate,
                channels: 2,
                frames,
                channel_mask: None,
                bitrate,
                in_wav: false,
                // Antwort 445: ReplayGain aus dem SV7-Kopf
                stream_gain: sv7_stream_gain(&d.header),
            },
            src: Source::Mpc7(Box::new(d)),
            pos: 0,
            skip: 0,
            buf: Vec::new(),
        })
    }

    /// Dekodiert weiter und hängt an `out` an; `Ok(false)` am Ende.
    fn decode_more(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        match &mut self.src {
            Source::Frames {
                data,
                stream,
                units,
                dec,
                next,
                ended,
            } => {
                if *ended {
                    return Ok(false);
                }
                let Some(u) = units.get(*next) else {
                    *ended = true;
                    dec.finish(out)?;
                    return Ok(!out.is_empty());
                };
                let end = units
                    .get(*next + 1)
                    .map(|n| n.first)
                    .unwrap_or(stream.frames.len());
                for f in &stream.frames[u.first..end] {
                    let bytes = &data[f.offset..f.offset + f.header.len];
                    dec.push(bytes, out)?;
                }
                *next += 1;
                Ok(true)
            }
            Source::Mpc(w) => w.next(out),
            Source::Mpc7(d) => d.next(out),
        }
    }

    /// Hängt die nächsten Samples (verschachtelt, `f32`) an `out` an; `Ok(false)` am Ende.
    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        let ch = usize::from(self.format.channels);
        loop {
            if self.buf.is_empty() {
                let mut b = std::mem::take(&mut self.buf);
                if !self.decode_more(&mut b)? && b.is_empty() {
                    return Ok(false);
                }
                self.buf = b;
                if self.buf.is_empty() {
                    continue;
                }
            }
            let frames = (self.buf.len() / ch) as u64;
            let drop = self.skip.min(frames);
            self.skip -= drop;
            let rest = frames - drop;
            if rest == 0 {
                self.buf.clear();
                continue;
            }
            // nie über die angegebene Länge hinaus (Musepack; Elementarströme: Summe der Rahmen)
            let take = rest.min(self.format.frames.saturating_sub(self.pos));
            if take == 0 {
                self.buf.clear();
                return Ok(false);
            }
            let from = drop as usize * ch;
            out.extend_from_slice(&self.buf[from..from + take as usize * ch]);
            self.buf.clear();
            self.pos += take;
            return Ok(true);
        }
    }

    /// Springt genau zu Frame `frame` (höchstens ans Ende); liefert die neue Lage.
    pub fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        let target = frame.min(self.format.frames);
        self.buf.clear();
        match &mut self.src {
            Source::Frames {
                units,
                dec,
                next,
                ended,
                stream,
                ..
            } => {
                let u = units
                    .partition_point(|u| u.start <= target)
                    .saturating_sub(1);
                // ein (DTS: zwei) Einheiten davor beginnen: Überlappung der Filterbank
                let back = if stream.kind == StreamKind::Dts { 2 } else { 1 };
                let s = u.saturating_sub(back);
                dec.reset();
                *next = s;
                *ended = false;
                self.skip = target - units.get(s).map(|u| u.start).unwrap_or(0);
            }
            Source::Mpc(w) => {
                let path = w.path.clone();
                let offset = w.offset;
                let (nw, _) = MpcWorker::start(path, offset, target)?;
                *w = nw;
                self.skip = 0;
            }
            Source::Mpc7(d) => {
                d.seek(target)?;
                self.skip = 0;
            }
        }
        self.pos = target;
        Ok(target)
    }
}

/// Musepack-SV7-Datei aus 16-Bit-Stereo-Samples (44,1 kHz) – nur für Tests und Fuzz-Startdateien
/// (kein SV7-Kodierer im Container; Kodierer von `oxideav-musepack`).
#[doc(hidden)]
pub fn sv7_test_file(stereo: &[i16]) -> Vec<u8> {
    use oxideav_musepack::sv7_pcm_encode::{encode_sv7_from_pcm_s16, Sv7EncoderSettings};
    encode_sv7_from_pcm_s16(stereo, 2, 0, &Sv7EncoderSettings::default())
        .map(|e| e.bytes)
        .unwrap_or_default()
}

/// Bezugspegel der Musepack-ReplayGain-Werte im Stromkopf (dB), wie beim Referenzdekoder.
const MPC_GAIN_REF: f32 = 64.82;

/// Frames je Nachricht des Musepack-Threads.
const MPC_CHUNK: usize = 1152 * 4;

enum MpcMsg {
    Info(Box<musepack_rs::MusepackInfo>),
    Pcm(Vec<f32>),
    Err(String),
}

/// Musepack-Dekoder in einem eigenen Thread (der Dekoder der Crate ist nicht `Send`).
struct MpcWorker {
    path: PathBuf,
    offset: u64,
    rx: mpsc::Receiver<MpcMsg>,
    done: bool,
}

impl MpcWorker {
    /// Startet ab Frame `skip` (vorher dekodierte Samples werden verworfen).
    fn start(
        path: PathBuf,
        offset: u64,
        skip: u64,
    ) -> Result<(MpcWorker, musepack_rs::MusepackInfo)> {
        let (tx, rx) = mpsc::sync_channel(2);
        let p = path.clone();
        std::thread::Builder::new()
            .name("jam-audio-mpc".into())
            .spawn(move || mpc_thread(&p, offset, skip, &tx))
            .map_err(AudioError::Io)?;
        let info = match rx.recv() {
            Ok(MpcMsg::Info(i)) => *i,
            Ok(MpcMsg::Err(e)) => return Err(AudioError::Decode(format!("Musepack: {e}"))),
            _ => return Err(AudioError::Decode("Musepack: Dekoder beendet".into())),
        };
        Ok((
            MpcWorker {
                path,
                offset,
                rx,
                done: false,
            },
            info,
        ))
    }

    fn next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.done {
            return Ok(false);
        }
        match self.rx.recv() {
            Ok(MpcMsg::Pcm(p)) => {
                out.extend_from_slice(&p);
                Ok(true)
            }
            Ok(MpcMsg::Err(e)) => {
                self.done = true;
                Err(AudioError::Decode(format!("Musepack: {e}")))
            }
            Ok(MpcMsg::Info(_)) | Err(_) => {
                self.done = true;
                Ok(false)
            }
        }
    }
}

fn mpc_thread(path: &Path, offset: u64, mut skip: u64, tx: &mpsc::SyncSender<MpcMsg>) {
    use std::io::{BufReader, Seek, SeekFrom};
    let open = || -> std::result::Result<musepack_rs::MpcDecoder, String> {
        let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
        musepack_rs::MpcDecoder::from_reader(Box::new(BufReader::new(f))).map_err(|e| e.0)
    };
    let mut d = match open() {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(MpcMsg::Err(e));
            return;
        }
    };
    let ch = usize::from(d.info().channels.max(1));
    if tx.send(MpcMsg::Info(Box::new(d.info().clone()))).is_err() {
        return;
    }
    let mut buf = vec![0f32; MPC_CHUNK * ch];
    loop {
        let n = match d.read_f32(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                let _ = tx.send(MpcMsg::Err(e.0));
                return;
            }
        };
        if n == 0 {
            return;
        }
        let drop = (skip as usize).min(n);
        skip -= drop as u64;
        if drop == n {
            continue;
        }
        if tx
            .send(MpcMsg::Pcm(buf[drop * ch..n * ch].to_vec()))
            .is_err()
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dts_order_to_wave() {
        // C L R SL SR LFE → L R C LFE SL SR
        let o = elementary::dts_order(9, true).unwrap();
        assert_eq!(wave_permutation(Some(&o), 6), vec![1, 2, 0, 5, 3, 4]);
        assert_eq!(wave_permutation(None, 3), vec![0, 1, 2]);
        assert_eq!(wave_permutation(Some(&o), 5), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn garbage_is_not_sniffed() {
        let dir = std::env::temp_dir().join(format!("jam-lossy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("x.mpc");
        std::fs::write(&p, b"MPCK\0\0\0garbage").unwrap();
        assert_eq!(sniff_file(&p), Some(Kind::Musepack));
        assert!(Lossy::open(&p, Kind::Musepack).is_err());
        std::fs::write(&p, b"MP+\x07rest").unwrap();
        // SV7 seit H5: kaputter Kopf ist ein Dekodierfehler
        assert!(matches!(
            Lossy::open(&p, Kind::Musepack),
            Err(AudioError::Decode(_))
        ));
        std::fs::write(&p, b"nothing here at all").unwrap();
        assert_eq!(sniff_file(&p), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
