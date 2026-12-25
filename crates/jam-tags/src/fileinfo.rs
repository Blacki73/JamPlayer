//! Dateiinfo (V2, `docs/spec/ui-fileinfo.md` v0.1): Tags und technische Daten einer Datei
//! lesen und Tags schreiben, über `lofty`.
//!
//! - Gelesen wird zuerst das Haupttag des Formats, fehlende Felder aus den übrigen Tags (z. B.
//!   RIFF-INFO neben ID3v2 in WAV).
//! - Geschrieben wird in das Haupttag (angelegt, falls es fehlt); bei WAV zusätzlich in
//!   RIFF-INFO, das JamPlayer selbst zum Anzeigen liest; bei APE/WavPack/TTA zusätzlich in ein
//!   schon vorhandenes ID3v1 (F2). TTA kennt `lofty` nicht: Kopf und Anhang über
//!   [`crate::apefile`] (Rückfrage 380). Formate, deren Haupttag `lofty` nur
//!   lesen kann, sind nicht schreibbar ([`FileInfo::writable`]).
//! - **Sicherheit (Auftrag V2):** [`write_tags`] schreibt nur in die gelesene Datei und nur,
//!   wenn Größe und Änderungszeit noch dem Stand beim Lesen entsprechen ([`Stamp`]).
//!
//! Die Anzeige-Texte (deutsche Zahlen- und Datumsformate, Rückfrage 197) liefern die
//! `*_text`-Funktionen.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::ItemKey;
use lofty::tag::{Tag, TagSupport, TagType};

/// Bearbeitbare Felder (leer = nicht gesetzt).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagFields {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: String,
    pub track: String,
    pub comment: String,
    pub lyrics: String,
}

impl TagFields {
    /// Felder mit ihren Tag-Schlüsseln (ohne Liedtext).
    fn keyed(&self) -> [(ItemKey, &str); 8] {
        [
            (ItemKey::TrackTitle, &self.title),
            (ItemKey::TrackArtist, &self.artist),
            (ItemKey::AlbumTitle, &self.album),
            (ItemKey::AlbumArtist, &self.album_artist),
            (ItemKey::Genre, &self.genre),
            (ItemKey::RecordingDate, &self.year),
            (ItemKey::TrackNumber, &self.track),
            (ItemKey::Comment, &self.comment),
        ]
    }
}

/// Stand der Datei beim Lesen: Größe und Änderungszeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub size: u64,
    pub modified: Option<SystemTime>,
}

impl Stamp {
    /// Stand der Datei `path` jetzt.
    pub fn of(path: &Path) -> std::io::Result<Stamp> {
        let m = std::fs::metadata(path)?;
        Ok(Stamp {
            size: m.len(),
            modified: m.modified().ok(),
        })
    }
}

/// Eingebettetes Bild (Cover).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    /// MIME-Typ, soweit bekannt (`image/jpeg`, `image/png`)
    pub mime: Option<String>,
    pub data: Vec<u8>,
}

/// Inhalt der Dateiinfo.
#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub path: PathBuf,
    pub stamp: Stamp,
    pub tags: TagFields,
    /// Tags lassen sich schreiben.
    pub writable: bool,
    /// Formatname („WAVE (PCM)“, „MP3“, „FLAC“ …); `None` = von `lofty` nicht erkannt.
    pub format: Option<String>,
    pub duration: Option<Duration>,
    pub sample_rate: Option<u32>,
    /// Bitrate in kbit/s.
    pub bitrate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u8>,
    /// ReplayGain Titel und Album (Text aus dem Tag, z. B. „-6.50 dB“).
    pub replay_gain: (Option<String>, Option<String>),
    /// ReplayGain-Spitzenwerte Titel und Album (Text aus dem Tag).
    pub replay_gain_peak: (Option<String>, Option<String>),
    /// Eingebettetes Cover (Vorderseite, sonst das erste Bild).
    pub cover: Option<Cover>,
}

/// Fehler beim Schreiben.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// Format nicht schreibbar.
    ReadOnly,
    /// Datei seit dem Lesen geändert (Größe oder Änderungszeit).
    Changed,
    /// Sonstiger Fehler (Text).
    Failed(String),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::ReadOnly => write!(f, "Dieses Format kann JAM|Player nicht beschreiben."),
            WriteError::Changed => write!(
                f,
                "Die Datei wurde seit dem Öffnen geändert; nicht gespeichert."
            ),
            WriteError::Failed(e) => write!(f, "Speichern fehlgeschlagen: {e}"),
        }
    }
}

/// Formatname für die Anzeige.
fn format_name(t: FileType) -> String {
    match t {
        FileType::Aac => "AAC (ADTS)",
        FileType::Aiff => "AIFF",
        FileType::Ape => "Monkey's Audio (APE)",
        FileType::Dff => "DSDIFF",
        FileType::Dsf => "DSF",
        FileType::Flac => "FLAC",
        FileType::Mpeg => "MP3",
        FileType::Mp4 => "MP4 (AAC/ALAC)",
        FileType::Mpc => "Musepack",
        FileType::Opus => "Ogg Opus",
        FileType::Vorbis => "Ogg Vorbis",
        FileType::Speex => "Ogg Speex",
        FileType::Wav => "WAVE (PCM)",
        FileType::WavPack => "WavPack",
        FileType::Custom(n) => n,
        _ => "Audio",
    }
    .to_owned()
}

/// Text eines Schlüssels aus dem ersten Tag, das ihn hat (Haupttag zuerst).
fn lookup(tags: &[&Tag], keys: &[ItemKey]) -> String {
    for t in tags {
        for k in keys {
            if let Some(s) = t.get_string(*k).filter(|s| !s.is_empty()) {
                return s.to_owned();
            }
        }
    }
    String::new()
}

/// Liest Tags und technische Daten. Ohne erkanntes Format bleiben Tags leer, die Datei ist
/// dann nicht schreibbar; nur ein Lesefehler der Datei selbst ist ein Fehler.
///
/// H2: Eine Panik in einem Leser (lofty, eigene Leser) wird zum Fehler – Bibliothek,
/// Dateiinfo und Playlist überspringen die Datei, statt dass der Thread endet.
pub fn read(path: &Path) -> Result<FileInfo, String> {
    jam_core::guard_result("Tags lesen", || read_unguarded(path))
}

fn read_unguarded(path: &Path) -> Result<FileInfo, String> {
    let stamp = Stamp::of(path).map_err(|e| e.to_string())?;
    let mut info = FileInfo {
        path: path.to_path_buf(),
        stamp,
        tags: TagFields::default(),
        writable: false,
        format: None,
        duration: None,
        sample_rate: None,
        bitrate: None,
        bit_depth: None,
        channels: None,
        replay_gain: (None, None),
        replay_gain_peak: (None, None),
        cover: None,
    };
    if let Some(h) = crate::apefile::tta_header(path) {
        read_tta(path, &mut info, h);
        return Ok(info);
    }
    if crate::elementary::sniff_file(path).is_some() {
        if let Ok(Some((_, s))) = crate::elementary::read_file(path) {
            read_elementary(path, &mut info, &s);
            return Ok(info);
        }
    }
    // F4: DSD, Tracker-Module, MIDI – eigene Leser; schreibbar nur DSF (ID3v2, F6c)
    if crate::dsd::sniff_file(path).is_some() {
        if let Ok(d) = crate::dsd::parse(path) {
            read_dsd(path, &mut info, &d);
            return Ok(info);
        }
    }
    if crate::tracker::sniff_file(path).is_some() {
        if let Ok(m) = crate::tracker::read(path) {
            read_module(&mut info, &m);
            return Ok(info);
        }
    }
    if crate::midi::sniff_file(path) {
        if let Ok(m) = crate::midi::read(path) {
            read_midi(&mut info, &m);
            return Ok(info);
        }
    }
    let Ok(file) = lofty::probe::Probe::open(path)
        .and_then(|p| p.guess_file_type().map_err(Into::into))
        .and_then(|p| p.read())
    else {
        return Ok(info);
    };
    let ft = file.file_type();
    info.format = Some(format_name(ft));
    info.writable = ft.tag_support(ft.primary_tag_type()) == TagSupport::ReadWrite;
    let p = file.properties();
    info.duration = Some(p.duration());
    info.sample_rate = p.sample_rate();
    info.bitrate = p.audio_bitrate().or(p.overall_bitrate());
    info.bit_depth = p.bit_depth();
    info.channels = p.channels();
    let mut tags: Vec<&Tag> = Vec::new();
    tags.extend(file.primary_tag());
    tags.extend(
        file.tags()
            .iter()
            .filter(|t| t.tag_type() != ft.primary_tag_type()),
    );
    fill_tags(&mut info, &tags);
    if matches!(ft, FileType::Ape | FileType::WavPack | FileType::Mpc) {
        ape_cover(path, &mut info);
    }
    Ok(info)
}

/// Titelbild aus dem APEv2 am Dateiende (`lofty` überträgt APE-Bilder nicht ins `Tag`).
fn ape_cover(path: &Path, info: &mut FileInfo) {
    if let Ok((Some(ape), _)) = crate::apefile::read_raw(path) {
        if let Some(p) = crate::apefile::cover(&ape) {
            info.cover = Some(Cover {
                mime: p.mime_type().map(|m| m.as_str().to_owned()),
                data: p.data().to_vec(),
            });
        }
    }
}

/// Titelbild ins APEv2 am Dateiende schreiben (`.ape`/`.wv` nach dem Speichern über `lofty`).
fn write_ape_cover(path: &Path, c: &Cover) -> std::io::Result<()> {
    let (ape, _) = crate::apefile::read_raw(path)?;
    let mut ape = ape.unwrap_or_default();
    crate::apefile::set_cover(&mut ape, &c.data, c.mime.as_deref());
    crate::apefile::write_tags(path, &ape, None)
}

/// TTA (F2): technische Daten aus dem Kopf, Tags aus APEv2 und ID3v1 am Ende.
fn read_tta(path: &Path, info: &mut FileInfo, h: crate::apefile::TtaHeader) {
    info.format = Some("TTA".into());
    info.writable = true;
    info.sample_rate = Some(h.sample_rate).filter(|&r| r > 0);
    info.bit_depth = u8::try_from(h.bits).ok();
    info.channels = u8::try_from(h.channels).ok();
    if h.sample_rate > 0 {
        let secs = f64::from(h.samples) / f64::from(h.sample_rate);
        info.duration = Some(Duration::from_secs_f64(secs));
        let end = std::fs::File::open(path)
            .and_then(|mut f| crate::apefile::scan(&mut f))
            .map(|t| t.audio_end)
            .unwrap_or(info.stamp.size);
        if secs > 0.0 {
            let kbit = end.saturating_sub(h.offset) as f64 * 8.0 / secs / 1000.0;
            info.bitrate = Some(kbit.round() as u32);
        }
    }
    let Ok((ape, id3)) = crate::apefile::read_tags(path) else {
        return;
    };
    let tags: Vec<&Tag> = ape.iter().chain(id3.iter()).collect();
    fill_tags(info, &tags);
    ape_cover(path, info);
}

/// AC-3/E-AC-3/DTS (F3): technische Daten aus den Rahmenköpfen. Tags werden nur gelesen,
/// falls vorhanden (ID3v2 am Anfang, APEv2/ID3v1 am Ende), nie geschrieben (Antwort 390).
fn read_elementary(path: &Path, info: &mut FileInfo, s: &crate::elementary::Stream) {
    let name = s.kind.name();
    info.format = Some(if s.in_wav {
        format!("{name} (in WAV)")
    } else {
        name.to_owned()
    });
    info.sample_rate = Some(s.sample_rate);
    info.channels = u8::try_from(s.channels()).ok().filter(|&c| c > 0);
    if s.sample_rate > 0 {
        info.duration = Some(Duration::from_secs_f64(
            s.total_samples as f64 / f64::from(s.sample_rate),
        ));
    }
    info.bitrate = s.bitrate().map(|b| (b as f64 / 1000.0).round() as u32);
    let mut tags: Vec<Tag> = Vec::new();
    if !s.in_wav {
        tags.extend(leading_id3(path));
    }
    if let Ok((ape, id3)) = crate::apefile::read_tags(path) {
        tags.extend(ape);
        tags.extend(id3);
    }
    if !tags.is_empty() {
        fill_tags(info, &tags.iter().collect::<Vec<_>>());
    }
}

/// ID3v2 am Dateianfang (Rohströme).
fn leading_id3(path: &Path) -> Option<Tag> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 10];
    f.read_exact(&mut head).ok()?;
    let len = crate::rawid3::id3v2_len(&head);
    if len == 0 || len > 64 << 20 {
        return None;
    }
    let mut b = head.to_vec();
    b.resize(len, 0);
    f.read_exact(&mut b[10..]).ok()?;
    crate::rawid3::parse(&b)
}

/// DSF/DSDIFF (F4): Kopfdaten (Rate = DSD-Abtastrate, 1 Bit), Tags aus ID3v2 bzw. `DIIN`.
fn read_dsd(path: &Path, info: &mut FileInfo, d: &crate::dsd::DsdFile) {
    info.format = Some(d.format_name());
    info.sample_rate = Some(d.rate);
    info.bit_depth = Some(1);
    info.channels = u8::try_from(d.channels).ok();
    info.duration = Some(d.duration());
    info.bitrate = Some((u64::from(d.rate) * u64::from(d.channels) / 1000) as u32);
    info.writable = d.container == crate::dsd::Container::Dsf;
    if let Some(t) = crate::dsd::read_tag(path, d) {
        fill_tags(info, &[&t]);
    }
}

/// Tracker-Modul (F4): Titel aus dem Modul, Instrumentennamen (und IT-Nachricht) als
/// Kommentar, Dauer aus der Zeitleiste; Wiedergabe in Stereo.
fn read_module(info: &mut FileInfo, m: &crate::tracker::ModuleInfo) {
    info.format = Some(m.kind.name().into());
    info.duration = Some(m.duration);
    info.channels = Some(2);
    info.tags.title = m.title.clone();
    let mut c = m.instruments.join("\n");
    if !m.message.is_empty() {
        c = if c.is_empty() {
            m.message.clone()
        } else {
            format!("{}\n\n{c}", m.message)
        };
    }
    info.tags.comment = c;
}

/// MIDI (F4): Titel (Spurname bzw. Karaoke-`@T`), Copyright als Kommentar, Dauer.
fn read_midi(info: &mut FileInfo, m: &crate::midi::Smf) {
    info.format = Some(if m.karaoke {
        format!("MIDI (Format {}, Karaoke)", m.format)
    } else {
        format!("MIDI (Format {})", m.format)
    });
    info.duration = Some(m.duration);
    info.channels = Some(2);
    info.tags.title = m.title.clone().unwrap_or_default();
    info.tags.comment = m.copyright.clone().unwrap_or_default();
}

/// Felder, ReplayGain und Cover aus `tags` (Haupttag zuerst).
fn fill_tags(info: &mut FileInfo, tags: &[&Tag]) {
    let tags = tags.to_vec();
    info.tags = TagFields {
        title: lookup(&tags, &[ItemKey::TrackTitle]),
        artist: lookup(&tags, &[ItemKey::TrackArtist]),
        album: lookup(&tags, &[ItemKey::AlbumTitle]),
        album_artist: lookup(&tags, &[ItemKey::AlbumArtist]),
        genre: lookup(&tags, &[ItemKey::Genre]),
        year: lookup(&tags, &[ItemKey::RecordingDate, ItemKey::Year]),
        track: lookup(&tags, &[ItemKey::TrackNumber]),
        comment: lookup(&tags, &[ItemKey::Comment]),
        lyrics: lookup(&tags, &[ItemKey::Lyrics, ItemKey::UnsyncLyrics]),
    };
    let rg = |k| Some(lookup(&tags, &[k])).filter(|s| !s.is_empty());
    info.replay_gain = (
        rg(ItemKey::ReplayGainTrackGain),
        rg(ItemKey::ReplayGainAlbumGain),
    );
    // Opus: R128-Gain (F3), nur ohne ReplayGain-Tags
    if info.replay_gain == (None, None) {
        let r128 = |k| {
            rg(k)
                .and_then(|v| r128_gain_db(&v))
                .map(|g| format!("{g:+.2} dB"))
        };
        info.replay_gain = (r128(ItemKey::R128TrackGain), r128(ItemKey::R128AlbumGain));
    }
    info.replay_gain_peak = (
        rg(ItemKey::ReplayGainTrackPeak),
        rg(ItemKey::ReplayGainAlbumPeak),
    );
    info.cover = tags.iter().find_map(|t| {
        let pic = t
            .get_picture_type(PictureType::CoverFront)
            .or_else(|| t.pictures().first())?;
        Some(Cover {
            mime: pic.mime_type().map(|m| m.as_str().to_owned()),
            data: pic.data().to_vec(),
        })
    });
}

/// Opus-Tag `R128_TRACK_GAIN`/`R128_ALBUM_GAIN` (ganze Zahl in 1/256 dB, Bezug −23 LUFS,
/// RFC 7845 §5.2.1) als ReplayGain-Wert in dB (Bezug −18 LUFS, also 5 dB mehr; F3).
pub fn r128_gain_db(s: &str) -> Option<f32> {
    let q: i32 = s.trim().parse().ok()?;
    (-32768..=32767)
        .contains(&q)
        .then_some(q as f32 / 256.0 + 5.0)
}

/// Setzt bzw. entfernt die Felder in `tag`.
fn apply(tag: &mut Tag, fields: &TagFields, lyrics: bool) {
    for (k, v) in fields.keyed() {
        if v.trim().is_empty() {
            tag.remove_key(k);
        } else {
            tag.insert_text(k, v.trim().to_owned());
        }
    }
    if lyrics {
        // ID3v2 kennt nur ungetakteten Liedtext (USLT); Vorbis/MP4: LYRICS
        tag.remove_key(ItemKey::Lyrics);
        tag.remove_key(ItemKey::UnsyncLyrics);
        if !fields.lyrics.trim().is_empty()
            && !tag.insert_text(ItemKey::Lyrics, fields.lyrics.clone())
        {
            tag.insert_text(ItemKey::UnsyncLyrics, fields.lyrics.clone());
        }
    }
}

/// Schreibt `fields` in die Datei `path`, wenn sie sich seit `stamp` nicht geändert hat.
/// Liefert den neuen Stand.
pub fn write_tags(path: &Path, stamp: Stamp, fields: &TagFields) -> Result<Stamp, WriteError> {
    let now = Stamp::of(path).map_err(|e| WriteError::Failed(e.to_string()))?;
    if now != stamp {
        return Err(WriteError::Changed);
    }
    write_file(path, fields, None)?;
    Stamp::of(path).map_err(|e| WriteError::Failed(e.to_string()))
}

/// Tags (und wahlweise das Titelbild) in eine eben erzeugte Datei schreiben (X4: Konverter),
/// ohne Prüfung des Stands.
pub fn write_new(path: &Path, fields: &TagFields, cover: Option<&Cover>) -> Result<(), WriteError> {
    write_file(path, fields, cover)
}

/// Setzt das Titelbild (Vorderseite) in `tag`.
fn set_cover(tag: &mut Tag, c: &Cover) {
    tag.remove_picture_type(PictureType::CoverFront);
    let mut b = Picture::unchecked(c.data.clone()).pic_type(PictureType::CoverFront);
    if let Some(m) = &c.mime {
        b = b.mime_type(MimeType::from_str(m));
    }
    tag.push_picture(b.build());
}

/// TTA (F2): APEv2 am Ende ersetzen, ein vorhandenes ID3v1 mitschreiben.
fn write_tta(path: &Path, fields: &TagFields, cover: Option<&Cover>) -> Result<(), WriteError> {
    let fail = |e: std::io::Error| WriteError::Failed(e.to_string());
    let (ape, id3) = crate::apefile::read_tags(path).map_err(fail)?;
    let mut ape = ape.unwrap_or_else(|| Tag::new(TagType::Ape));
    apply(&mut ape, fields, true);
    let mut ape = lofty::ape::ApeTag::from(ape);
    if let Some(c) = cover {
        crate::apefile::set_cover(&mut ape, &c.data, c.mime.as_deref());
    }
    let id3 = id3.map(|mut t| {
        apply(&mut t, fields, false);
        t
    });
    crate::apefile::write_tags(path, &ape, id3.as_ref()).map_err(fail)
}

/// DSF (F6c, Antwort 397): ID3v2 am Metadatenzeiger ersetzen bzw. anhängen.
fn write_dsf(path: &Path, fields: &TagFields, cover: Option<&Cover>) -> Result<(), WriteError> {
    use lofty::tag::TagExt;
    let fail = |e: std::io::Error| WriteError::Failed(e.to_string());
    let d = crate::dsd::parse(path).map_err(fail)?;
    if d.container != crate::dsd::Container::Dsf {
        return Err(WriteError::ReadOnly);
    }
    // vorhandenes ID3v2 als Grundlage (übrige Felder und Bilder bleiben)
    let mut tag = d
        .id3
        .and_then(|_| crate::dsd::read_tag(path, &d))
        .unwrap_or_else(|| Tag::new(TagType::Id3v2));
    apply(&mut tag, fields, true);
    if let Some(c) = cover {
        set_cover(&mut tag, c);
    }
    let id3 = lofty::id3::v2::Id3v2Tag::from(tag);
    let mut bytes = Vec::new();
    id3.dump_to(&mut bytes, WriteOptions::default())
        .map_err(|e| WriteError::Failed(e.to_string()))?;
    crate::dsd::write_dsf_id3(path, &bytes).map_err(fail)
}

fn write_file(path: &Path, fields: &TagFields, cover: Option<&Cover>) -> Result<(), WriteError> {
    if crate::apefile::tta_header(path).is_some() {
        return write_tta(path, fields, cover);
    }
    match crate::dsd::sniff_file(path) {
        Some(crate::dsd::Container::Dsf) => return write_dsf(path, fields, cover),
        Some(crate::dsd::Container::Dff) => return Err(WriteError::ReadOnly),
        None => {}
    }
    let mut file = lofty::probe::Probe::open(path)
        .and_then(|p| p.guess_file_type().map_err(Into::into))
        .and_then(|p| p.read())
        .map_err(|e| WriteError::Failed(e.to_string()))?;
    let ft = file.file_type();
    let primary = ft.primary_tag_type();
    if ft.tag_support(primary) != TagSupport::ReadWrite {
        return Err(WriteError::ReadOnly);
    }
    if file.tag(primary).is_none() {
        file.insert_tag(Tag::new(primary));
    }
    if let Some(t) = file.tag_mut(primary) {
        apply(t, fields, true);
        if let Some(c) = cover {
            set_cover(t, c);
        }
    }
    // APE/WavPack (F2), Musepack (F3): ein vorhandenes ID3v1 am Ende mit den neuen Werten
    if matches!(ft, FileType::Ape | FileType::WavPack | FileType::Mpc) {
        if let Some(t) = file.tag_mut(TagType::Id3v1) {
            apply(t, fields, false);
        }
    }
    // WAV: auch RIFF-INFO (liest JamPlayer selbst); ohne Liedtext (kein Feld dafür)
    if ft == FileType::Wav && ft.tag_support(TagType::RiffInfo) == TagSupport::ReadWrite {
        if file.tag(TagType::RiffInfo).is_none() {
            file.insert_tag(Tag::new(TagType::RiffInfo));
        }
        if let Some(t) = file.tag_mut(TagType::RiffInfo) {
            apply(t, fields, false);
        }
    }
    file.save_to_path(path, WriteOptions::default())
        .map_err(|e| WriteError::Failed(e.to_string()))?;
    match cover {
        Some(c) if matches!(ft, FileType::Ape | FileType::WavPack | FileType::Mpc) => {
            write_ape_cover(path, c).map_err(|e| WriteError::Failed(e.to_string()))
        }
        _ => Ok(()),
    }
}

/// Zahl mit Tausenderpunkten (deutsch): 16758158 → „16.758.158“.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Größe: „15,98 MB (16.758.158)“ (1 MB = 1024 × 1024 Byte; unter 1 MB in KB).
pub fn size_text(bytes: u64) -> String {
    let (v, unit) = if bytes >= 1 << 30 {
        (bytes as f64 / f64::from(1u32 << 30), "GB")
    } else if bytes >= 1 << 20 {
        (bytes as f64 / f64::from(1u32 << 20), "MB")
    } else {
        (bytes as f64 / 1024.0, "KB")
    };
    format!(
        "{} {unit} ({})",
        format!("{v:.2}").replace('.', ","),
        thousands(bytes)
    )
}

/// Dauer: „1:35.000“ (Minuten:Sekunden.Millisekunden; ab einer Stunde „1:02:03.004“).
pub fn duration_text(d: Duration) -> String {
    let ms = d.as_millis();
    let (h, m, s, f) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{f:03}")
    } else {
        format!("{m}:{s:02}.{f:03}")
    }
}

/// Kanäle als Wort.
fn channels_text(c: u8) -> String {
    match c {
        1 => "Mono".into(),
        2 => "Stereo".into(),
        n => format!("{n} Kanäle"),
    }
}

/// Qualität: „44100 Hz, 1411 kbps, 16 bit, Stereo“ (fehlende Teile entfallen).
pub fn quality_text(info: &FileInfo) -> String {
    let mut parts = Vec::new();
    if let Some(r) = info.sample_rate {
        parts.push(format!("{r} Hz"));
    }
    if let Some(b) = info.bitrate.filter(|&b| b > 0) {
        parts.push(format!("{b} kbps"));
    }
    if let Some(d) = info.bit_depth.filter(|&d| d > 0) {
        parts.push(format!("{d} bit"));
    }
    if let Some(c) = info.channels.filter(|&c| c > 0) {
        parts.push(channels_text(c));
    }
    parts.join(", ")
}

/// Datum und Uhrzeit „TT.MM.JJJJ HH:MM:SS“ mit Abstand `offset_secs` zu UTC.
pub fn date_text_with_offset(t: SystemTime, offset_secs: i32) -> String {
    let utc: chrono::DateTime<chrono::Utc> = t.into();
    let tz = chrono::FixedOffset::east_opt(offset_secs)
        .unwrap_or_else(|| chrono::FixedOffset::east_opt(0).expect("0 gültig"));
    utc.with_timezone(&tz)
        .format("%d.%m.%Y %H:%M:%S")
        .to_string()
}

/// Datum und Uhrzeit in Ortszeit „TT.MM.JJJJ HH:MM:SS“.
pub fn date_text(t: SystemTime) -> String {
    let local: chrono::DateTime<chrono::Local> = t.into();
    local.format("%d.%m.%Y %H:%M:%S").to_string()
}

/// ReplayGain-Wert deutsch: „-6.5 dB“ → „−6,50 dB“; fehlt → „-“.
pub fn gain_text(v: Option<&str>) -> String {
    let Some(v) = v else {
        return "-".into();
    };
    let num: String = v
        .trim()
        .trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace())
        .to_owned();
    match num.trim().parse::<f64>() {
        Ok(x) => format!("{x:+.2} dB").replace('.', ",").replace('-', "−"),
        Err(_) => v.to_owned(),
    }
}

/// ReplayGain „Titel / Album“.
pub fn replay_gain_text(info: &FileInfo) -> String {
    format!(
        "{} / {}",
        gain_text(info.replay_gain.0.as_deref()),
        gain_text(info.replay_gain.1.as_deref())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r128_to_replay_gain() {
        assert_eq!(r128_gain_db("0"), Some(5.0));
        assert_eq!(r128_gain_db("-2560"), Some(-5.0));
        assert_eq!(r128_gain_db(" 128 "), Some(5.5));
        assert_eq!(r128_gain_db("-6 dB"), None);
        assert_eq!(r128_gain_db("40000"), None);
    }

    #[test]
    fn number_and_time_formats() {
        // Testfall 2 (deutsch)
        assert_eq!(size_text(16_758_158), "15,98 MB (16.758.158)");
        assert_eq!(size_text(1000), "0,98 KB (1.000)");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000_000), "1.000.000");
        // Testfall 1: Dauer
        assert_eq!(duration_text(Duration::from_secs(95)), "1:35.000");
        assert_eq!(
            duration_text(Duration::from_millis(3_723_004)),
            "1:02:03.004"
        );
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_595_282);
        assert_eq!(date_text_with_offset(t, 3600), "18.12.2026 13:01:22");
        assert_eq!(gain_text(Some("-6.5 dB")), "−6,50 dB");
        assert_eq!(gain_text(Some("+1.25 dB")), "+1,25 dB");
        assert_eq!(gain_text(None), "-");
    }
}
