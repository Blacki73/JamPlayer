//! Dateidekodierung über symphonia (reines Rust); WavPack, TTA und Monkey's Audio über
//! [`crate::lossless`] (F2).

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

/// Dekodiert eine Datei in verschachtelte `f32`-Samples im Quellformat.
pub struct FileDecoder {
    inner: Inner,
    spec: AudioSpec,
}

enum Inner {
    Sym(SymDecoder),
    Lossless(Box<Lossless>),
}

/// Dekodierung über symphonia.
struct SymDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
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
    pub fn open(path: &Path, id: TrackId) -> Result<(Self, TrackInfo)> {
        if let Some(kind) = lossless::sniff_file(path) {
            return Self::open_lossless(path, kind, id);
        }
        let file = File::open(path)?;
        let ext = path.extension().and_then(|e| e.to_str());
        let (dec, mut info) = Self::from_source(Box::new(file), ext, None, path, id)?;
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
        let sample_rate = params
            .sample_rate
            .ok_or_else(|| AudioError::Unsupported("Abtastrate unbekannt".into()))?;
        let channels = params
            .channels
            .as_ref()
            .map(|c| c.count())
            .ok_or_else(|| AudioError::Unsupported("Kanalzahl unbekannt".into()))?;
        let channels = u16::try_from(channels)
            .map_err(|_| AudioError::Unsupported(format!("{channels} Kanäle")))?;
        let channel_layout = match params.channels.as_ref() {
            Some(Channels::Positioned(pos)) => speakers_from_bits(pos.bits()),
            _ => default_layout(channels),
        };
        let duration = match (time_base, track.duration) {
            (Some(tb), Some(d)) => tb
                .calc_duration(d)
                .map(|t| Duration::from_secs_f64(t.as_secs_f64().max(0.0))),
            _ => None,
        }
        .or_else(|| {
            track
                .num_frames
                .map(|n| AudioSpec::new(sample_rate, channels).duration_of_frames(n))
        });

        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default().gapless(true))
            .map_err(sym_err)?;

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
                    track_id,
                    time_base,
                    spec,
                    skip_frames: 0,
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

    pub fn spec(&self) -> AudioSpec {
        self.spec
    }

    /// Hängt die Samples des nächsten Pakets an `out` an. `Ok(false)` am Dateiende.
    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        match &mut self.inner {
            Inner::Sym(d) => d.decode_next(out),
            Inner::Lossless(d) => d.decode_next(out),
        }
    }

    /// Springt exakt zu Frame `target` (Ausgabe beginnt genau dort). Liefert das erreichte Frame
    /// (nur größer als `target`, wenn das Format nicht genauer suchen kann).
    pub fn seek_frame(&mut self, target: u64) -> Result<u64> {
        match &mut self.inner {
            Inner::Sym(d) => d.seek_frame(target),
            Inner::Lossless(d) => Ok(d.seek_frame(target)),
        }
    }

    /// Springt an `pos`. Gibt die erreichte Position zurück.
    pub fn seek(&mut self, pos: Duration) -> Result<Duration> {
        match &mut self.inner {
            Inner::Sym(d) => d.seek(pos),
            Inner::Lossless(d) => {
                let rate = f64::from(self.spec.sample_rate);
                let f = d.seek_frame((pos.as_secs_f64() * rate).round() as u64);
                Ok(Duration::from_secs_f64(f as f64 / rate))
            }
        }
    }
}

impl SymDecoder {
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(false),
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(false)
                }
                Err(e) => return Err(sym_err(e)),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let buf = match self.decoder.decode(&packet) {
                Ok(b) => b,
                // Einzelne beschädigte Pakete überspringen (wie übliche Player).
                Err(SymError::DecodeError(_)) => continue,
                Err(e) => return Err(sym_err(e)),
            };
            if buf.frames() == 0 {
                continue;
            }
            if buf.spec().channels().count() != usize::from(self.spec.channels) {
                return Err(AudioError::Unsupported(
                    "Kanalzahl ändert sich innerhalb der Datei".into(),
                ));
            }
            buf.copy_to_vec_interleaved(&mut self.scratch);
            let ch = usize::from(self.spec.channels);
            let frames = self.scratch.len() / ch;
            let skip = (self.skip_frames as usize).min(frames);
            self.skip_frames -= skip as u64;
            if skip < frames {
                out.extend_from_slice(&self.scratch[skip * ch..]);
                return Ok(true);
            }
        }
    }

    fn seek_frame(&mut self, target: u64) -> Result<u64> {
        let rate = f64::from(self.spec.sample_rate);
        // knapp davor zielen, Rest exakt überspringen
        let t = (target as f64 - 0.5).max(0.0) / rate;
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
        let time = Time::try_from_secs_f64(pos.as_secs_f64())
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
        self.decoder.reset();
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
                .map(|t| Duration::from_secs_f64(t.as_secs_f64().max(0.0)))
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
    for tag in tags {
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
