//! Netzströme (Y1): eine Quelle ohne Länge und ohne Spulen.
//!
//! Die Engine kennt kein HTTP. Ein [`StreamOpener`] (in JamPlayer `jam_net::Radio`) liefert zu
//! einer Adresse einen Bytestrom. Dekodiert wird in einem eigenen Thread ([`StreamDecoder`]),
//! damit der Engine-Thread bei leerem Netzpuffer nicht blockiert: er bekommt dann
//! [`Step::Pending`] und versucht es im nächsten Durchlauf wieder.
//!
//! **Neuer Teilstrom (Y2, Antwort 275):** Nach einem Wiederverbinden bzw. einer
//! HLS-Diskontinuität beginnt der Server einen neuen Strom (Ogg-, FLAC-, WAV-Kopf …). Der
//! Leser meldet dann einmal Ende (`Ok(0)`), und [`OpenedStream::restart`] liefert `true`: Der
//! Dekoder wird über demselben Leser neu angelegt. Ändert sich dabei das Format (Abtastrate,
//! Kanäle), baut die Engine ihren Konverter neu.
//!
//! **Spulbare Quelle (Y5, Podcasts):** Liefert der Öffner eine [`SeekSource`] (z. B. eine
//! Datei auf einem HTTP-Server mit Range-Anfragen), behält der Titel seine Länge, und die
//! Engine kann spulen: der Befehl geht an den Dekodier-Thread, der die Antwort zurückmeldet.

use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use std::sync::Mutex;

use jam_core::channels::Speaker;
use jam_core::{AudioSpec, TrackId, TrackInfo};
use symphonia::core::io::{MediaSource, ReadOnlySource};

use crate::decoder::FileDecoder;
use crate::error::{AudioError, Result};

/// Längste Wartezeit auf das Erkennen des Formats beim Öffnen.
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);
/// Gepufferte dekodierte Blöcke zwischen Dekodier- und Engine-Thread.
const DECODED_BLOCKS: usize = 16;
/// Längste Wartezeit auf das Ergebnis eines Spulbefehls (Netz).
const SEEK_TIMEOUT: Duration = Duration::from_secs(20);
/// Höchstens so viele Bytes je Lesezugriff des Dekoders auf einen Livestrom: Symphonia liest
/// sonst Blöcke bis 32 KiB voraus, und die gelesene Lage eilte dem Dekoder weit voraus
/// (BUG-045).
const STREAM_READ_CHUNK: usize = 4096;

/// Meldefunktion der Hörposition ([`OpenedStream::played`]).
pub type PlayedFn = Arc<dyn Fn(u64) + Send + Sync>;

/// Spulbare Quelle mit bekannter (oder unbekannter) Länge in Bytes (Y5).
pub trait SeekSource: Read + Seek + Send + Sync {
    fn byte_len(&self) -> Option<u64>;
}

/// Hülle für Symphonia.
struct Seekable(Box<dyn SeekSource>);

impl Read for Seekable {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

impl Seek for Seekable {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.0.seek(pos)
    }
}

impl MediaSource for Seekable {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.0.byte_len()
    }
}

/// Ein geöffneter Netzstrom.
pub struct OpenedStream {
    /// Nutzdaten (ohne Metadaten); blockiert, bis Daten da sind; `Ok(0)` = Ende.
    pub reader: Box<dyn Read + Send + Sync>,
    /// Dateiendung als Hinweis für das Format (`mp3`, `aac`, `ogg`, `flac` …).
    pub ext: Option<String>,
    /// MIME-Typ aus `Content-Type`.
    pub mime: Option<String>,
    /// Beendet den Strom (ein blockierendes `read` kehrt mit `Ok(0)` zurück).
    pub close: Arc<dyn Fn() + Send + Sync>,
    /// Nach `Ok(0)` des Lesers: `true`, wenn danach ein neuer Teilstrom folgt (Dekoder neu
    /// anlegen); `false` = wirklich zu Ende. `None` = keine Teilströme.
    pub restart: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    /// Spulbare Quelle (Y5): wird statt `reader` gelesen; der Titel behält seine Länge.
    pub seekable: Option<Box<dyn SeekSource>>,
    /// Hörposition (BUG-045): die Engine meldet, bis zu welchem Byte von `reader` (gezählt
    /// ab dem Öffnen, über Teilströme hinweg) sie dekodiertes Audio übernommen hat. Damit
    /// folgen Titelwechsel dem hörbaren statt dem gelesenen Abschnitt.
    pub played: Option<Arc<dyn Fn(u64) + Send + Sync>>,
}

/// Öffnet Netzadressen für die Engine.
pub trait StreamOpener: Send + Sync {
    /// Strom zu `url` öffnen; `tag` ist die Kennung der Quelle ([`jam_core::TrackSource::tag`]).
    fn open(&self, url: &str, tag: u64) -> std::result::Result<OpenedStream, String>;
}

/// Ist `path` eine Netzadresse (`http://`, `https://`), die über einen [`StreamOpener`] läuft?
pub fn is_stream_url(path: &Path) -> bool {
    path.to_str().is_some_and(|s| {
        let l = s.get(..8).unwrap_or(s).to_ascii_lowercase();
        l.starts_with("http://") || l.starts_with("https://")
    })
}

/// Ergebnis eines Dekodierschritts.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Samples angehängt
    Data,
    /// gerade nichts da (Netzpuffer leer)
    Pending,
    /// Strom zu Ende
    End,
}

/// Nachricht des Dekodier-Threads.
enum Block {
    /// Samples und gelesene Bytes des Lesers nach ihrem Dekodieren
    Samples(Vec<f32>, u64),
    /// neuer Teilstrom mit anderem Format
    Format(AudioSpec, Vec<Speaker>),
    Error(String),
    /// Ergebnis eines Spulbefehls (Bildnummer)
    Seeked(std::result::Result<u64, String>),
    /// spulbare Quelle zu Ende (der Thread wartet auf weitere Spulbefehle)
    End,
}

/// Dekodiert einen Netzstrom in einem eigenen Thread.
pub(crate) struct StreamDecoder {
    spec: AudioSpec,
    /// Kanalbelegung nach einem Formatwechsel, bis die Engine sie abholt
    format_change: Option<Vec<Speaker>>,
    rx: Receiver<Block>,
    close: Arc<dyn Fn() + Send + Sync>,
    thread: Option<JoinHandle<()>>,
    /// Spulbefehle an den Dekodier-Thread (nur spulbare Quellen)
    seek_tx: Option<mpsc::Sender<u64>>,
    /// Meldung der Hörposition an den Öffner ([`OpenedStream::played`])
    played: Option<Arc<dyn Fn(u64) + Send + Sync>>,
    /// gelesene Bytes nach dem zuletzt abgeholten Block (für [`StreamDecoder::take_played`])
    mark: Option<u64>,
}

impl StreamDecoder {
    /// Öffnet `url` über `opener`, wartet auf das Erkennen des Formats und startet das
    /// Dekodieren.
    pub(crate) fn open(
        opener: &dyn StreamOpener,
        url: &str,
        tag: u64,
        id: TrackId,
    ) -> Result<(Self, TrackInfo)> {
        let s = opener.open(url, tag).map_err(AudioError::Decode)?;
        let close = s.close.clone();
        let played = s.played.clone();
        // Hörposition ab jetzt von der Engine (vor dem ersten Lesen des Dekoders)
        if let Some(f) = &played {
            f(0);
        }
        let (info_tx, info_rx) = mpsc::channel();
        let (tx, rx) = mpsc::sync_channel(DECODED_BLOCKS);
        let path = PathBuf::from(url);
        let (seek_tx, seek_rx) = mpsc::channel();
        let seekable = s.seekable.is_some();
        let thread = std::thread::Builder::new()
            .name("jam-audio-stream".into())
            .spawn(move || {
                if s.seekable.is_some() {
                    run_seekable(s, path, id, info_tx, tx, seek_rx)
                } else {
                    run(s, path, id, info_tx, tx)
                }
            })
            .map_err(AudioError::Io)?;
        let fail = |e: AudioError| {
            close();
            e
        };
        let (spec, info) = match info_rx.recv_timeout(PROBE_TIMEOUT) {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => return Err(fail(AudioError::Unsupported(e))),
            Err(RecvTimeoutError::Timeout) => {
                return Err(fail(AudioError::Decode(
                    "Strom: Format nicht erkannt (Zeitüberschreitung)".into(),
                )))
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(fail(AudioError::Decode("Strom beendet".into())))
            }
        };
        Ok((
            StreamDecoder {
                spec,
                format_change: None,
                rx,
                close,
                thread: Some(thread),
                seek_tx: seekable.then_some(seek_tx),
                played,
                mark: None,
            },
            info,
        ))
    }

    /// Spulbar (Y5)?
    pub(crate) fn seekable(&self) -> bool {
        self.seek_tx.is_some()
    }

    /// Zur Bildnummer `target` spulen; wartet auf den Dekodier-Thread (verwirft dabei die
    /// noch gepufferten Blöcke von vorher).
    pub(crate) fn seek_frame(&mut self, target: u64) -> Result<u64> {
        let tx = self
            .seek_tx
            .as_ref()
            .ok_or_else(|| AudioError::Unsupported("Strom: kein Spulen".into()))?;
        tx.send(target)
            .map_err(|_| AudioError::Decode("Strom beendet".into()))?;
        let deadline = std::time::Instant::now() + SEEK_TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(Block::Seeked(r)) => return r.map_err(AudioError::Decode),
                Ok(Block::Format(spec, layout)) => {
                    self.spec = spec;
                    self.format_change = Some(layout);
                }
                Ok(Block::Error(e)) => return Err(AudioError::Decode(e)),
                Ok(Block::Samples(..) | Block::End) => {}
                Err(RecvTimeoutError::Timeout) => {
                    return Err(AudioError::Decode("Spulen: Zeitüberschreitung".into()))
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(AudioError::Decode("Strom beendet".into()))
                }
            }
        }
    }

    pub(crate) fn spec(&self) -> AudioSpec {
        self.spec
    }

    /// Byte-Marke des zuletzt abgeholten Blocks samt Meldefunktion des Öffners (einmal): die
    /// Engine ruft sie auf, sobald die Ausgabe diesen Block erreicht hat (BUG-045).
    pub(crate) fn take_played(&mut self) -> Option<(u64, PlayedFn)> {
        let m = self.mark.take()?;
        Some((m, self.played.clone()?))
    }

    /// Neue Kanalbelegung nach einem Formatwechsel (einmal); das Format steht in
    /// [`StreamDecoder::spec`].
    pub(crate) fn take_format_change(&mut self) -> Option<Vec<Speaker>> {
        self.format_change.take()
    }

    /// Hängt vorhandene Samples an `out` an, ohne zu blockieren. Nach einem Formatwechsel
    /// kommt einmal `Data` ohne Samples (siehe [`StreamDecoder::take_format_change`]).
    pub(crate) fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<Step> {
        match self.rx.try_recv() {
            Ok(Block::Samples(v, mark)) => {
                out.extend_from_slice(&v);
                self.mark = Some(mark);
                Ok(Step::Data)
            }
            Ok(Block::Format(spec, layout)) => {
                self.spec = spec;
                self.format_change = Some(layout);
                Ok(Step::Data)
            }
            Ok(Block::Error(e)) => Err(AudioError::Decode(e)),
            Ok(Block::End) => Ok(Step::End),
            // verspätete Antwort (nach einer Zeitüberschreitung): nichts zu tun
            Ok(Block::Seeked(_)) => Ok(Step::Pending),
            Err(TryRecvError::Empty) => Ok(Step::Pending),
            Err(TryRecvError::Disconnected) => Ok(Step::End),
        }
    }
}

impl Drop for StreamDecoder {
    fn drop(&mut self) {
        (self.close)();
        // wartender Dekodier-Thread (spulbare Quelle am Ende) endet ohne Befehlskanal
        self.seek_tx = None;
        // Empfänger zuerst weg, damit ein blockiertes `send` endet
        let (_, dummy) = mpsc::sync_channel(1);
        drop(std::mem::replace(&mut self.rx, dummy));
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

type ProbeResult = std::result::Result<(AudioSpec, TrackInfo), String>;

/// Ein Leser für mehrere Dekoder nacheinander (Teilströme); zählt die gelesenen Bytes und
/// liest höchstens [`STREAM_READ_CHUNK`] auf einmal.
#[derive(Clone)]
struct SharedReader(
    Arc<Mutex<Box<dyn Read + Send + Sync>>>,
    Arc<std::sync::atomic::AtomicU64>,
);

impl SharedReader {
    fn new(r: Box<dyn Read + Send + Sync>) -> Self {
        SharedReader(Arc::new(Mutex::new(r)), Arc::default())
    }

    /// Bisher gelesene Bytes.
    fn count(&self) -> u64 {
        self.1.load(std::sync::atomic::Ordering::Acquire)
    }
}

impl Read for SharedReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = buf.len().min(STREAM_READ_CHUNK);
        let got = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .read(&mut buf[..n])?;
        self.1
            .fetch_add(got as u64, std::sync::atomic::Ordering::AcqRel);
        Ok(got)
    }
}

fn open_decoder(
    reader: &SharedReader,
    ext: Option<&str>,
    mime: Option<&str>,
    path: &Path,
    id: TrackId,
) -> Result<(FileDecoder, TrackInfo)> {
    let source = Box::new(ReadOnlySource::new(reader.clone()));
    FileDecoder::from_source(source, ext, mime, path, id)
}

/// Dekodier-Thread einer spulbaren Quelle (Y5): Länge bleibt; Spulbefehle zwischen den
/// Blöcken; am Ende wartet er auf weitere Befehle, bis die Engine den Dekoder fallen lässt.
fn run_seekable(
    s: OpenedStream,
    path: PathBuf,
    id: TrackId,
    info_tx: mpsc::Sender<ProbeResult>,
    tx: SyncSender<Block>,
    seek_rx: Receiver<u64>,
) {
    let OpenedStream {
        ext,
        mime,
        seekable,
        ..
    } = s;
    let Some(src) = seekable else {
        return;
    };
    let source = Box::new(Seekable(src));
    let mut dec = match FileDecoder::from_source(source, ext.as_deref(), mime.as_deref(), &path, id)
    {
        Ok((dec, info)) => {
            let _ = info_tx.send(Ok((dec.spec(), info)));
            dec
        }
        Err(e) => {
            let _ = info_tx.send(Err(e.to_string()));
            return;
        }
    };
    drop(info_tx);
    let mut buf = Vec::new();
    let mut ended = false;
    loop {
        let cmd = if ended {
            match seek_rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        } else {
            match seek_rx.try_recv() {
                Ok(c) => Some(c),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        };
        if let Some(target) = cmd {
            let r = dec.seek_frame(target).map_err(|e| e.to_string());
            ended = false;
            if tx.send(Block::Seeked(r)).is_err() {
                return;
            }
            continue;
        }
        buf.clear();
        match dec.decode_next(&mut buf) {
            Ok(true) => {
                if tx
                    .send(Block::Samples(std::mem::take(&mut buf), 0))
                    .is_err()
                {
                    return;
                }
            }
            Ok(false) => {
                ended = true;
                if tx.send(Block::End).is_err() {
                    return;
                }
            }
            Err(e) => {
                ended = true;
                if tx.send(Block::Error(e.to_string())).is_err() {
                    return;
                }
            }
        }
    }
}

fn run(
    s: OpenedStream,
    path: PathBuf,
    id: TrackId,
    info_tx: mpsc::Sender<ProbeResult>,
    tx: SyncSender<Block>,
) {
    let OpenedStream {
        reader,
        ext,
        mime,
        restart,
        ..
    } = s;
    let reader = SharedReader::new(reader);
    let (mut dec, mut spec) =
        match open_decoder(&reader, ext.as_deref(), mime.as_deref(), &path, id) {
            Ok((dec, mut info)) => {
                // ohne Länge: auch eine im Kopf angegebene gilt nicht (Livestrom)
                info.duration = None;
                let spec = dec.spec();
                let _ = info_tx.send(Ok((spec, info)));
                (dec, spec)
            }
            Err(e) => {
                let _ = info_tx.send(Err(e.to_string()));
                return;
            }
        };
    drop(info_tx);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let failure = match dec.decode_next(&mut buf) {
            Ok(true) => {
                let mark = reader.count();
                if tx
                    .send(Block::Samples(std::mem::take(&mut buf), mark))
                    .is_err()
                {
                    return;
                }
                continue;
            }
            Ok(false) => None,
            Err(e) => Some(e.to_string()),
        };
        // Ende bzw. Fehler: folgt ein neuer Teilstrom?
        if !restart.as_ref().is_some_and(|r| r()) {
            if let Some(e) = failure {
                let _ = tx.send(Block::Error(e));
            }
            return;
        }
        match open_decoder(&reader, ext.as_deref(), mime.as_deref(), &path, id) {
            Ok((d, info)) => {
                if d.spec() != spec {
                    spec = d.spec();
                    if tx.send(Block::Format(spec, info.channel_layout)).is_err() {
                        return;
                    }
                }
                dec = d;
            }
            Err(e) => {
                let _ = tx.send(Block::Error(format!("neuer Teilstrom: {e}")));
                return;
            }
        }
    }
}
