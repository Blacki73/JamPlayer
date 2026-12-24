//! Dateidekodierung über symphonia (reines Rust); WavPack, TTA und Monkey's Audio über
//! [`crate::lossless`] (F2); Musepack, AC-3/E-AC-3 und DTS über [`crate::lossy`] (F3), deren
//! Spuren in Matroska/MP4 über symphonia mit [`crate::lossy::FrameDecoder`]. Opus nur mit dem
//! Feature `opus` (Rückfrage 386).

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_core::channels::default_layout;
use jam_core::{AudioSpec, ReplayGain, Speaker, TrackId, TrackInfo};
use symphonia::core::audio::Channels;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{MetadataOptions, StandardTag};
use symphonia::core::units::{Time, TimeBase};

use crate::error::{AudioError, Result};
use crate::lossless::{self, Lossless};
use crate::lossy::{self, Codec, FrameDecoder, Lossy};
use symphonia::core::codecs::audio::well_known::{
    CODEC_ID_AC3, CODEC_ID_DCA, CODEC_ID_EAC3, CODEC_ID_OPUS,
};
use symphonia::core::codecs::registry::CodecRegistry;

/// Dekodiert eine Datei in verschachtelte `f32`-Samples im Quellformat.
pub struct FileDecoder {
    inner: Inner,
    spec: AudioSpec,
}

enum Inner {
    Sym(SymDecoder),
    Lossless(Box<Lossless>),
    Lossy(Box<Lossy>),
    /// F4: DSD, Tracker-Module, MIDI
    Other(Box<dyn FrameSource>),
}

/// Geöffnete F4-Quelle: Dekoder, Format, Frames, Lautsprecher.
type Opened = (Box<dyn FrameSource>, AudioSpec, u64, Vec<Speaker>);

/// Quelle mit eigener Dekodierung (F4).
trait FrameSource: Send {
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool>;
    fn seek_frame(&mut self, frame: u64) -> Result<u64>;
}

impl FrameSource for crate::dsd::Dsd {
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        crate::dsd::Dsd::decode_next(self, out)
    }
    fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        crate::dsd::Dsd::seek_frame(self, frame)
    }
}

/// DoP (H5): Samples als `f32` = S32-Wort / 2³¹ – exakt (höchstens 24 signifikante Bit), die
/// Ganzzahlausgabe des Geräts stellt das Wort wieder her.
impl FrameSource for crate::dop::DopReader {
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        let mut w = Vec::new();
        let more = self.next(&mut w)?;
        let scale = match self.format {
            crate::dop::DopFormat::S32 => 1.0 / 2147483648.0,
            crate::dop::DopFormat::S24 => 1.0 / 8388608.0,
        };
        out.extend(w.iter().map(|&s| s as f32 * scale));
        Ok(more)
    }
    fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        Ok(self.seek(frame))
    }
}

impl FrameSource for crate::tracker::Tracker {
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        crate::tracker::Tracker::decode_next(self, out)
    }
    fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        crate::tracker::Tracker::seek_frame(self, frame)
    }
}

impl FrameSource for crate::midi::Midi {
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        crate::midi::Midi::decode_next(self, out)
    }
    fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        crate::midi::Midi::seek_frame(self, frame)
    }
}

/// Opus: Vorlauf vor einem Sprungziel, 240 ms bei 48 kHz. RFC 7845 §4.6 nennt mindestens
/// 80 ms; damit wich `symphonia-opus` im Test nach dem Sprung noch um bis zu 0,05 ab, mit
/// 240 ms um weniger als 0,001.
const OPUS_PREROLL: u64 = 11520;

/// Paketdekoder des symphonia-Zweigs.
enum PacketDecoder {
    Sym(Box<dyn AudioDecoder>),
    /// AC-3/E-AC-3/DTS-Spur in Matroska/MP4 (F3)
    Frames(Box<FrameDecoder>),
}

/// Codecs von symphonia, mit dem Feature `opus` (Vorgabe) zusätzlich Opus (`symphonia-opus`).
fn codecs() -> &'static CodecRegistry {
    #[cfg(feature = "opus")]
    {
        static REG: std::sync::OnceLock<CodecRegistry> = std::sync::OnceLock::new();
        REG.get_or_init(|| {
            let mut r = CodecRegistry::new();
            symphonia::default::register_enabled_codecs(&mut r);
            r.register_audio_decoder::<symphonia_opus::OpusDecoder>();
            r
        })
    }
    #[cfg(not(feature = "opus"))]
    symphonia::default::get_codecs()
}

/// Kanäle einer Opus-Datei mit Vorbis-Belegung (RFC 7845 §5.1.1.2) in WAVE-Reihenfolge:
/// Quellkanal je Ausgabekanal.
fn opus_wave_order(ch: usize) -> Option<&'static [usize]> {
    Some(match ch {
        3 => &[0, 2, 1],
        5 => &[0, 2, 1, 3, 4],
        6 => &[0, 2, 1, 5, 3, 4],
        7 => &[0, 2, 1, 6, 5, 3, 4],
        8 => &[0, 2, 1, 7, 5, 6, 3, 4],
        _ => return None,
    })
}

/// Dekodierung über symphonia.
struct SymDecoder {
    format: Box<dyn FormatReader>,
    decoder: PacketDecoder,
    /// Opus: Vor- und Nachlauf selbst kürzen (der Dekoder tut es nicht), Kanäle umordnen
    opus: bool,
    /// beim Öffnen schon gelesenes erstes Paket (eigene Paketdekoder)
    first: Option<Vec<u8>>,
    /// Opus: Vorlauf in Frames (Zeitachse des Behälters = Titelzeit + Vorlauf)
    pre_skip: u64,
    track_id: u32,
    time_base: Option<TimeBase>,
    spec: AudioSpec,
    /// Nach einem Seek zu verwerfende Frames bis zur exakten Zielposition.
    skip_frames: u64,
    scratch: Vec<f32>,
}

fn sym_err(e: SymError) -> AudioError {
    match e {
        SymError::IoError(io) => AudioError::Io(io),
        SymError::Unsupported(m) => AudioError::Unsupported(m.to_string()),
        other => AudioError::Decode(other.to_string()),
    }
}

impl FileDecoder {
    /// Öffnet `path`. `id` wird in die zurückgegebenen Titelinformationen übernommen.
    ///
    /// H2: Öffnen, Dekodieren und Spulen sind abgeschottet – eine Panik in einem Dekoder
    /// (eigener Code oder Fremd-Crate, z. B. Überlaufprüfungen in symphonia, BUG-052) wird zu
    /// [`AudioError::Decode`]. Gilt für alle Nutzer (Engine, Konverter, Analyse).
    pub fn open(path: &Path, id: TrackId) -> Result<(Self, TrackInfo)> {
        jam_core::guard_result("Dekoder (Öffnen)", || Self::open_unguarded(path, id))
    }

    fn open_unguarded(path: &Path, id: TrackId) -> Result<(Self, TrackInfo)> {
        if let Some(kind) = lossless::sniff_file(path) {
            return Self::open_lossless(path, kind, id);
        }
        if let Some(kind) = lossy::sniff_file(path) {
            return Self::open_lossy(path, kind, id);
        }
        if let Some(r) = Self::open_other(path, id, None) {
            return r;
        }
        let file = File::open(path)?;
        let ext = path.extension().and_then(|e| e.to_str());
        let (dec, mut info) = Self::from_source_unguarded(Box::new(file), ext, None, path, id)?;
        read_riff_info(path, &mut info);
        Ok((dec, info))
    }

    /// Öffnet eine beliebige Quelle (auch nicht suchbar, z. B. ein Netzstrom, Y1). `ext` und
    /// `mime` helfen beim Erkennen des Formats; `path` kommt in die Titelinformationen.
    pub fn from_source(
        source: Box<dyn MediaSource>,
        ext: Option<&str>,
        mime: Option<&str>,
        path: &Path,
        id: TrackId,
    ) -> Result<(Self, TrackInfo)> {
        jam_core::guard_result("Dekoder (Öffnen)", || {
            Self::from_source_unguarded(source, ext, mime, path, id)
        })
    }

    fn from_source_unguarded(
        source: Box<dyn MediaSource>,
        ext: Option<&str>,
        mime: Option<&str>,
        path: &Path,
        id: TrackId,
    ) -> Result<(Self, TrackInfo)> {
        let mss = MediaSourceStream::new(source, Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = ext {
            hint.with_extension(ext);
        }
        if let Some(mime) = mime {
            hint.mime_type(mime);
        }
        let mut format = symphonia::default::get_probe()
            .probe(
                &hint,
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(sym_err)?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| AudioError::Unsupported("keine Audiospur".into()))?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| AudioError::Unsupported("keine Audio-Codec-Parameter".into()))?
            .clone();
        let track_id = track.id;
        let time_base = track.time_base;
        let (track_duration, track_frames) = (track.duration, track.num_frames);
        let own = match params.codec {
            c if c == CODEC_ID_AC3 || c == CODEC_ID_EAC3 => Some(Codec::Ac3),
            c if c == CODEC_ID_DCA => Some(Codec::Dts),
            _ => None,
        };
        let opus = params.codec == CODEC_ID_OPUS;
        // Eigene Paketdekoder: Format aus dem Kopf des ersten Pakets (Behälter geben es nicht
        // immer an)
        let mut first = None;
        let mut own_mask = None;
        let mut own_rate = None;
        if own.is_some() {
            loop {
                match format.next_packet() {
                    Ok(Some(p)) if p.track_id == track_id => {
                        let h = jam_tags::elementary::parse_ac3(&p.data)
                            .or_else(|| jam_tags::elementary::parse_dts(&p.data))
                            .ok_or_else(|| {
                                AudioError::Decode("Spur ohne gültigen Rahmen".into())
                            })?;
                        own_mask = Some(h.channel_mask).filter(|&m| m != 0);
                        own_rate = Some(h.sample_rate);
                        first = Some(p.data.to_vec());
                        break;
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => return Err(AudioError::Decode("Spur ohne Daten".into())),
                    Err(e) => return Err(sym_err(e)),
                }
            }
        }
        let sample_rate = own_rate
            .or(params.sample_rate)
            .ok_or_else(|| AudioError::Unsupported("Abtastrate unbekannt".into()))?;
        let channels = own_mask
            .map(|m| m.count_ones() as usize)
            .or_else(|| params.channels.as_ref().map(|c| c.count()))
            .ok_or_else(|| AudioError::Unsupported("Kanalzahl unbekannt".into()))?;
        let channels = u16::try_from(channels)
            .map_err(|_| AudioError::Unsupported(format!("{channels} Kanäle")))?;
        let channel_layout = match (own_mask, params.channels.as_ref()) {
            (Some(m), _) => speakers_from_bits(u64::from(m)),
            (None, Some(Channels::Positioned(pos)))
                if pos.bits().count_ones() == u32::from(channels) =>
            {
                speakers_from_bits(pos.bits())
            }
            _ => default_layout(channels),
        };
        let duration = match (time_base, track_duration) {
            (Some(tb), Some(d)) => tb
                .calc_duration(d)
                .map(|t| Duration::from_secs_f64(t.as_secs_f64().max(0.0))),
            _ => None,
        }
        .or_else(|| {
            track_frames.map(|n| AudioSpec::new(sample_rate, channels).duration_of_frames(n))
        });

        let decoder = match own {
            Some(c) => {
                let mut d = FrameDecoder::new(c)?;
                d.expect_channels(usize::from(channels));
                PacketDecoder::Frames(Box::new(d))
            }
            None => PacketDecoder::Sym(
                codecs()
                    .make_audio_decoder(&params, &AudioDecoderOptions::default().gapless(true))
                    .map_err(sym_err)?,
            ),
        };

        // Opus: Vorlauf (pre-skip, OpusHead Bytes 10–11) gehört zur Zeitachse des Behälters,
        // nicht zum Titel
        let pre_skip = match params.extra_data.as_deref() {
            Some(h) if opus && h.len() >= 12 && h.starts_with(b"OpusHead") => {
                u64::from(u16::from_le_bytes([h[10], h[11]]))
            }
            _ => 0,
        };
        let duration = duration.map(|d| {
            d.saturating_sub(AudioSpec::new(sample_rate, channels).duration_of_frames(pre_skip))
        });
        let spec = AudioSpec::new(sample_rate, channels);
        let mut info = TrackInfo {
            id,
            path: PathBuf::from(path),
            source_spec: spec,
            bits_per_sample: params.bits_per_sample,
            duration,
            title: None,
            artist: None,
            album: None,
            album_artist: None,
            genre: None,
            date: None,
            track_number: None,
            comment: None,
            replay_gain: ReplayGain::default(),
            channel_layout,
            start: Duration::ZERO,
            end: None,
            tag: 0,
        };
        read_tags(format.as_mut(), &mut info);

        Ok((
            Self {
                inner: Inner::Sym(SymDecoder {
                    format,
                    decoder,
                    opus,
                    first,
                    pre_skip,
                    track_id,
                    time_base,
                    spec,
                    skip_frames: pre_skip,
                    scratch: Vec::new(),
                }),
                spec,
            },
            info,
        ))
    }

    /// WavPack, TTA oder Monkey's Audio (F2).
    fn open_lossless(path: &Path, kind: lossless::Kind, id: TrackId) -> Result<(Self, TrackInfo)> {
        let dec = Lossless::open(path, kind)?;
        let f = &dec.format;
        let spec = AudioSpec::new(f.sample_rate, f.channels);
        let channel_layout = match f.channel_mask {
            Some(m) if m.count_ones() == u32::from(f.channels) => speakers_from_bits(u64::from(m)),
            _ => default_layout(f.channels),
        };
        let mut info = TrackInfo {
            id,
            path: PathBuf::from(path),
            source_spec: spec,
            bits_per_sample: Some(f.bits),
            duration: Some(spec.duration_of_frames(f.frames)),
            title: None,
            artist: None,
            album: None,
            album_artist: None,
            genre: None,
            date: None,
            track_number: None,
            comment: None,
            replay_gain: ReplayGain::default(),
            channel_layout,
            start: Duration::ZERO,
            end: None,
            tag: 0,
        };
        read_file_tags(path, &mut info);
        Ok((
            Self {
                inner: Inner::Lossless(Box::new(dec)),
                spec,
            },
            info,
        ))
    }

    /// Musepack, AC-3/E-AC-3 oder DTS (F3).
    fn open_lossy(path: &Path, kind: lossy::Kind, id: TrackId) -> Result<(Self, TrackInfo)> {
        let dec = Lossy::open(path, kind)?;
        let f = &dec.format;
        let spec = AudioSpec::new(f.sample_rate, f.channels);
        let channel_layout = match f.channel_mask {
            Some(m) if m.count_ones() == u32::from(f.channels) => speakers_from_bits(u64::from(m)),
            _ => default_layout(f.channels),
        };
        let mut info = TrackInfo {
            id,
            path: PathBuf::from(path),
            source_spec: spec,
            bits_per_sample: None,
            duration: Some(spec.duration_of_frames(f.frames)),
            title: None,
            artist: None,
            album: None,
            album_artist: None,
            genre: None,
            date: None,
            track_number: None,
            comment: None,
            replay_gain: ReplayGain::default(),
            channel_layout,
            start: Duration::ZERO,
            end: None,
            tag: 0,
        };
        if kind == lossy::Kind::Musepack {
            read_file_tags(path, &mut info);
            // ReplayGain aus dem Stromkopf, wenn das Tag keine hat (`mpcgain`)
            if let Some(g) = f.stream_gain {
                let rg = &mut info.replay_gain;
                if rg.track_gain_db.is_none() && rg.album_gain_db.is_none() {
                    rg.track_gain_db = g.title_db;
                    rg.album_gain_db = g.album_db;
                    rg.track_peak = rg.track_peak.or(g.title_peak);
                    rg.album_peak = rg.album_peak.or(g.album_peak);
                }
            }
        }
        Ok((
            Self {
                inner: Inner::Lossy(Box::new(dec)),
                spec,
            },
            info,
        ))
    }

    /// DSD-Datei als DoP öffnen (H5), wenn sie DoP mit `spec` ergibt (Rate = DSD-Rate / 16,
    /// gleiche Kanalzahl); sonst `None` (dann wie gewohnt nach PCM).
    pub fn open_dop(
        path: &Path,
        id: TrackId,
        spec: AudioSpec,
        format: crate::dop::DopFormat,
    ) -> Option<Result<(Self, TrackInfo)>> {
        let d = crate::dsd::Dsd::open(path, crate::formats::options().dsd_rate).ok()?;
        if crate::dop::pcm_rate(d.dsd_rate()) != spec.sample_rate || d.channels() != spec.channels {
            return None;
        }
        Self::open_other(path, id, Some(format))
    }

    /// F4: DSD, Tracker-Modul oder MIDI an der Kennung erkennen und öffnen; `None` = keins.
    /// DSD mit `dop` als DoP-Frames (H5).
    fn open_other(
        path: &Path,
        id: TrackId,
        dop: Option<crate::dop::DopFormat>,
    ) -> Option<Result<(Self, TrackInfo)>> {
        let opened: Result<Opened> = if jam_tags::dsd::sniff_file(path).is_some() {
            crate::dsd::Dsd::open(path, crate::formats::options().dsd_rate).map(|d| {
                let spec = match dop {
                    Some(_) => AudioSpec::new(crate::dop::pcm_rate(d.dsd_rate()), d.channels()),
                    None => AudioSpec::new(d.rate, d.channels()),
                };
                let layout = match d.channel_mask() {
                    Some(_) => d
                        .speakers()
                        .iter()
                        .flat_map(|&b| speakers_from_bits(u64::from(b)))
                        .collect(),
                    None => default_layout(d.channels()),
                };
                match dop {
                    Some(f) => {
                        let r = crate::dop::DopReader::new(d, f);
                        let frames = r.frames;
                        (Box::new(r) as Box<dyn FrameSource>, spec, frames, layout)
                    }
                    None => {
                        let frames = d.frames;
                        (Box::new(d) as Box<dyn FrameSource>, spec, frames, layout)
                    }
                }
            })
        } else if let Some(kind) = jam_tags::tracker::sniff_file(path) {
            crate::tracker::Tracker::open(path, kind).map(|t| {
                let spec = AudioSpec::new(crate::tracker::RATE, 2);
                let frames =
                    (t.duration.as_secs_f64() * f64::from(crate::tracker::RATE)).round() as u64;
                (
                    Box::new(t) as Box<dyn FrameSource>,
                    spec,
                    frames,
                    default_layout(2),
                )
            })
        } else if jam_tags::midi::sniff_file(path) {
            crate::midi::Midi::open(path).map(|m| {
                let spec = AudioSpec::new(crate::midi::RATE, 2);
                let frames = m.frames;
                (
                    Box::new(m) as Box<dyn FrameSource>,
                    spec,
                    frames,
                    default_layout(2),
                )
            })
        } else {
            return None;
        };
        Some(opened.map(|(src, spec, frames, channel_layout)| {
            let mut info = TrackInfo {
                id,
                path: PathBuf::from(path),
                source_spec: spec,
                bits_per_sample: None,
                duration: Some(spec.duration_of_frames(frames)),
                title: None,
                artist: None,
                album: None,
                album_artist: None,
                genre: None,
                date: None,
                track_number: None,
                comment: None,
                replay_gain: ReplayGain::default(),
                channel_layout,
                start: Duration::ZERO,
                end: None,
                tag: 0,
            };
            read_file_tags(path, &mut info);
            (
                Self {
                    inner: Inner::Other(src),
                    spec,
                },
                info,
            )
        }))
    }

    pub fn spec(&self) -> AudioSpec {
        self.spec
    }

    /// Hängt die Samples des nächsten Pakets an `out` an. `Ok(false)` am Dateiende.
    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        jam_core::guard_result("Dekoder", || match &mut self.inner {
            Inner::Sym(d) => d.decode_next(out),
            Inner::Lossless(d) => d.decode_next(out),
            Inner::Lossy(d) => d.decode_next(out),
            Inner::Other(d) => d.decode_next(out),
        })
    }

    /// Springt exakt zu Frame `target` (Ausgabe beginnt genau dort). Liefert das erreichte Frame
    /// (nur größer als `target`, wenn das Format nicht genauer suchen kann).
    pub fn seek_frame(&mut self, target: u64) -> Result<u64> {
        jam_core::guard_result("Dekoder (Spulen)", || match &mut self.inner {
            Inner::Sym(d) => d.seek_frame(target),
            Inner::Lossless(d) => Ok(d.seek_frame(target)),
            Inner::Lossy(d) => d.seek_frame(target),
            Inner::Other(d) => d.seek_frame(target),
        })
    }

    /// Springt an `pos`. Gibt die erreichte Position zurück.
    pub fn seek(&mut self, pos: Duration) -> Result<Duration> {
        jam_core::guard_result("Dekoder (Spulen)", || self.seek_unguarded(pos))
    }

    fn seek_unguarded(&mut self, pos: Duration) -> Result<Duration> {
        match &mut self.inner {
            Inner::Sym(d) => d.seek(pos),
            Inner::Lossless(d) => {
                let rate = f64::from(self.spec.sample_rate);
                let f = d.seek_frame((pos.as_secs_f64() * rate).round() as u64);
                Ok(Duration::from_secs_f64(f as f64 / rate))
            }
            Inner::Lossy(d) => {
                let rate = f64::from(self.spec.sample_rate);
                let f = d.seek_frame((pos.as_secs_f64() * rate).round() as u64)?;
                Ok(Duration::from_secs_f64(f as f64 / rate))
            }
            Inner::Other(d) => {
                let rate = f64::from(self.spec.sample_rate);
                let f = d.seek_frame((pos.as_secs_f64() * rate).round() as u64)?;
                Ok(Duration::from_secs_f64(f as f64 / rate))
            }
        }
    }
}

impl SymDecoder {
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        let ch = usize::from(self.spec.channels);
        loop {
            if let PacketDecoder::Frames(d) = &mut self.decoder {
                if let Some(first) = self.first.take() {
                    self.scratch.clear();
                    d.push(&first, &mut self.scratch)?;
                    if self.emit(out) {
                        return Ok(true);
                    }
                    continue;
                }
            }
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return self.finish(out),
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return self.finish(out)
                }
                Err(e) => return Err(sym_err(e)),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let decoder = match &mut self.decoder {
                PacketDecoder::Sym(d) => d,
                PacketDecoder::Frames(d) => {
                    self.scratch.clear();
                    match d.push(&packet.data, &mut self.scratch) {
                        Ok(()) => {}
                        // beschädigte Rahmen überspringen
                        Err(AudioError::Decode(_)) => {
                            d.reset();
                            continue;
                        }
                        Err(e) => return Err(e),
                    }
                    if self.emit(out) {
                        return Ok(true);
                    }
                    continue;
                }
            };
            let buf = match decoder.decode(&packet) {
                Ok(b) => b,
                // Einzelne beschädigte Pakete überspringen (wie übliche Player).
                Err(SymError::DecodeError(_)) => continue,
                Err(e) => return Err(sym_err(e)),
            };
            if buf.frames() == 0 {
                continue;
            }
            if buf.spec().channels().count() != ch {
                return Err(AudioError::Unsupported(
                    "Kanalzahl ändert sich innerhalb der Datei".into(),
                ));
            }
            buf.copy_to_vec_interleaved(&mut self.scratch);
            if self.opus {
                self.opus_fixup(&packet);
            }
            if self.emit(out) {
                return Ok(true);
            }
        }
    }

    /// Opus (`symphonia-opus`): Vor- und Nachlauf laut Paket kürzen (der Dekoder tut es nicht),
    /// Vorbis-Kanalfolge in WAVE-Reihenfolge bringen.
    fn opus_fixup(&mut self, packet: &symphonia::core::packet::Packet) {
        let ch = usize::from(self.spec.channels);
        let frames = self.scratch.len() / ch;
        let (mut ts, te) = (packet.trim_start.get(), packet.trim_end.get());
        // Vorlauf (pre-skip): Pakete vor Zeitpunkt 0 haben einen negativen Zeitstempel
        let pts = packet.pts.get();
        if pts < 0 && ts == 0 {
            ts = pts.unsigned_abs();
        }
        if ts > 0 || te > 0 {
            let from = (ts as usize).min(frames);
            let to = frames - (te as usize).min(frames - from);
            self.scratch.truncate(to * ch);
            self.scratch.drain(..from * ch);
        }
        if let Some(order) = opus_wave_order(ch) {
            let mut tmp = vec![0.0f32; ch];
            for f in self.scratch.chunks_exact_mut(ch) {
                for (o, &src) in tmp.iter_mut().zip(order) {
                    *o = f[src];
                }
                f.copy_from_slice(&tmp);
            }
        }
    }

    /// Dateiende: bei eigenen Paketdekodern zurückgehaltene Rahmen ausgeben.
    fn finish(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if let PacketDecoder::Frames(d) = &mut self.decoder {
            self.scratch.clear();
            d.finish(&mut self.scratch)?;
            if self.emit(out) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `scratch` nach dem Verwerfen von `skip_frames` an `out` anhängen; `true`, wenn etwas
    /// übrig blieb.
    fn emit(&mut self, out: &mut Vec<f32>) -> bool {
        let ch = usize::from(self.spec.channels);
        let frames = self.scratch.len() / ch;
        let skip = (self.skip_frames as usize).min(frames);
        self.skip_frames -= skip as u64;
        if skip < frames {
            out.extend_from_slice(&self.scratch[skip * ch..frames * ch]);
            true
        } else {
            false
        }
    }

    fn seek_frame(&mut self, target: u64) -> Result<u64> {
        let rate = f64::from(self.spec.sample_rate);
        // knapp davor zielen, Rest exakt überspringen; Opus: Vorlauf, damit der Dekoder
        // eingeschwungen ist
        let aim = if self.opus {
            target.saturating_sub(OPUS_PREROLL)
        } else {
            target
        };
        let t = (aim as f64 - 0.5).max(0.0) / rate;
        let reached = self.seek(Duration::from_secs_f64(t))?;
        let reached = (reached.as_secs_f64() * rate).round() as u64;
        if reached < target {
            self.skip_frames += target - reached;
            Ok(target)
        } else {
            Ok(reached)
        }
    }

    fn seek(&mut self, pos: Duration) -> Result<Duration> {
        let rate = f64::from(self.spec.sample_rate);
        let offset = self.pre_skip as f64 / rate;
        let time = Time::try_from_secs_f64(pos.as_secs_f64() + offset)
            .ok_or_else(|| AudioError::Decode("ungültige Zielposition".into()))?;
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(sym_err)?;
        match &mut self.decoder {
            PacketDecoder::Sym(d) => d.reset(),
            PacketDecoder::Frames(d) => d.reset(),
        }
        self.first = None;
        let delta = seeked.required_ts.get() - seeked.actual_ts.get();
        self.skip_frames = match self.time_base {
            Some(tb) if delta > 0 => {
                let secs = tb
                    .calc_duration(symphonia::core::units::Duration::new(delta as u64))
                    .map(|t| t.as_secs_f64())
                    .unwrap_or(0.0);
                (secs * f64::from(self.spec.sample_rate)).round() as u64
            }
            _ => 0,
        };
        let reached = match self.time_base {
            Some(tb) => tb
                .calc_time(seeked.required_ts)
                .map(|t| Duration::from_secs_f64((t.as_secs_f64() - offset).max(0.0)))
                .unwrap_or(pos),
            None => pos,
        };
        Ok(reached)
    }
}

fn read_tags(format: &mut dyn FormatReader, info: &mut TrackInfo) {
    let mut meta = format.metadata();
    let Some(rev) = meta.skip_to_latest() else {
        return;
    };
    let tags = rev
        .media
        .tags
        .iter()
        .chain(rev.per_track.iter().flat_map(|t| t.metadata.tags.iter()));
    let mut r128 = (None, None);
    for tag in tags {
        // Opus: R128-Gain (Q7.8 dB gegen −23 LUFS, RFC 7845 §5.2.1)
        if let symphonia::core::meta::RawValue::String(v) = &tag.raw.value {
            if tag.raw.key.eq_ignore_ascii_case("R128_TRACK_GAIN") {
                r128.0 = jam_tags::fileinfo::r128_gain_db(v);
            } else if tag.raw.key.eq_ignore_ascii_case("R128_ALBUM_GAIN") {
                r128.1 = jam_tags::fileinfo::r128_gain_db(v);
            }
        }
        match &tag.std {
            Some(StandardTag::TrackTitle(v)) if info.title.is_none() => {
                info.title = Some(v.to_string())
            }
            Some(StandardTag::Artist(v)) if info.artist.is_none() => {
                info.artist = Some(v.to_string())
            }
            Some(StandardTag::Album(v)) if info.album.is_none() => info.album = Some(v.to_string()),
            Some(StandardTag::AlbumArtist(v)) if info.album_artist.is_none() => {
                info.album_artist = Some(v.to_string())
            }
            Some(StandardTag::Genre(v)) if info.genre.is_none() => info.genre = Some(v.to_string()),
            Some(StandardTag::Comment(v)) if info.comment.is_none() => {
                info.comment = Some(v.to_string())
            }
            Some(StandardTag::RecordingDate(v) | StandardTag::ReleaseDate(v))
                if info.date.is_none() =>
            {
                info.date = Some(v.to_string())
            }
            Some(StandardTag::RecordingYear(y) | StandardTag::ReleaseYear(y))
                if info.date.is_none() =>
            {
                info.date = Some(y.to_string())
            }
            Some(StandardTag::TrackNumber(n)) if info.track_number.is_none() => {
                info.track_number = u32::try_from(*n).ok()
            }
            Some(StandardTag::ReplayGainTrackGain(v)) => {
                info.replay_gain.track_gain_db = ReplayGain::parse_value(v)
            }
            Some(StandardTag::ReplayGainTrackPeak(v)) => {
                info.replay_gain.track_peak = ReplayGain::parse_value(v)
            }
            Some(StandardTag::ReplayGainAlbumGain(v)) => {
                info.replay_gain.album_gain_db = ReplayGain::parse_value(v)
            }
            Some(StandardTag::ReplayGainAlbumPeak(v)) => {
                info.replay_gain.album_peak = ReplayGain::parse_value(v)
            }
            _ => {}
        }
    }
    // R128 nur, wenn keine ReplayGain-Tags da sind
    let rg = &mut info.replay_gain;
    if rg.track_gain_db.is_none() && rg.album_gain_db.is_none() {
        rg.track_gain_db = r128.0;
        rg.album_gain_db = r128.1;
    }
}

/// RIFF-INFO-Tags einer WAV-Datei ergänzen (auch hinter den Audiodaten, die symphonia nicht
/// mehr liest; `jam_tags::riff`). Fehler werden ignoriert.
fn read_riff_info(path: &Path, info: &mut TrackInfo) {
    let Ok(mut f) = File::open(path) else {
        return;
    };
    let Ok(entries) = jam_tags::read_riff_info(&mut std::io::BufReader::new(&mut f)) else {
        return;
    };
    let t = jam_tags::BasicTags::from_riff_info(&entries);
    let fill = |dst: &mut Option<String>, src: Option<String>| {
        if dst.is_none() {
            *dst = src;
        }
    };
    fill(&mut info.title, t.title);
    fill(&mut info.artist, t.artist);
    fill(&mut info.album, t.album);
    fill(&mut info.album_artist, t.album_artist);
    fill(&mut info.genre, t.genre);
    fill(&mut info.date, t.date);
    fill(&mut info.comment, t.comment);
    if info.track_number.is_none() {
        info.track_number = t.track_number;
    }
}

/// Tags über `jam-tags` (APEv2/ID3v1 der F2-Formate, Rückfrage 380). Fehler werden ignoriert.
fn read_file_tags(path: &Path, info: &mut TrackInfo) {
    let Ok(fi) = jam_tags::fileinfo::read(path) else {
        return;
    };
    let t = &fi.tags;
    let some = |s: &str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
    info.title = some(&t.title);
    info.artist = some(&t.artist);
    info.album = some(&t.album);
    info.album_artist = some(&t.album_artist);
    info.genre = some(&t.genre);
    info.date = some(&t.year);
    info.comment = some(&t.comment);
    info.track_number = t
        .track
        .split('/')
        .next()
        .and_then(|n| n.trim().parse().ok());
    let rg = |v: &Option<String>| v.as_deref().and_then(ReplayGain::parse_value);
    info.replay_gain.track_gain_db = rg(&fi.replay_gain.0);
    info.replay_gain.album_gain_db = rg(&fi.replay_gain.1);
    info.replay_gain.track_peak = rg(&fi.replay_gain_peak.0);
    info.replay_gain.album_peak = rg(&fi.replay_gain_peak.1);
}

/// Kanäle liegen in aufsteigender Bitreihenfolge vor (wie bei WAVE_FORMAT_EXTENSIBLE).
fn speakers_from_bits(bits: u64) -> Vec<Speaker> {
    (0..64u8)
        .filter(|b| bits & (1u64 << b) != 0)
        .map(|b| match b {
            0 => Speaker::FrontLeft,
            1 => Speaker::FrontRight,
            2 => Speaker::FrontCenter,
            3 | 18 => Speaker::Lfe,
            4 => Speaker::BackLeft,
            5 => Speaker::BackRight,
            6 => Speaker::FrontLeftCenter,
            7 => Speaker::FrontRightCenter,
            8 => Speaker::BackCenter,
            9 => Speaker::SideLeft,
            10 => Speaker::SideRight,
            n => Speaker::Other(n),
        })
        .collect()
}
