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

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use std::sync::Mutex;

use jam_core::channels::Speaker;
use jam_core::{AudioSpec, TrackId, TrackInfo};
use symphonia::core::io::ReadOnlySource;

use crate::decoder::FileDecoder;
use crate::error::{AudioError, Result};

/// Längste Wartezeit auf das Erkennen des Formats beim Öffnen.
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);
/// Gepufferte dekodierte Blöcke zwischen Dekodier- und Engine-Thread.
const DECODED_BLOCKS: usize = 16;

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
    Samples(Vec<f32>),
    /// neuer Teilstrom mit anderem Format
    Format(AudioSpec, Vec<Speaker>),
    Error(String),
}

/// Dekodiert einen Netzstrom in einem eigenen Thread.
pub(crate) struct StreamDecoder {
    spec: AudioSpec,
    /// Kanalbelegung nach einem Formatwechsel, bis die Engine sie abholt
    format_change: Option<Vec<Speaker>>,
    rx: Receiver<Block>,
    close: Arc<dyn Fn() + Send + Sync>,
    thread: Option<JoinHandle<()>>,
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
        let (info_tx, info_rx) = mpsc::channel();
        let (tx, rx) = mpsc::sync_channel(DECODED_BLOCKS);
        let path = PathBuf::from(url);
        let thread = std::thread::Builder::new()
            .name("jam-audio-stream".into())
            .spawn(move || run(s, path, id, info_tx, tx))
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
            },
            info,
        ))
    }

    pub(crate) fn spec(&self) -> AudioSpec {
        self.spec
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
            Ok(Block::Samples(v)) => {
                out.extend_from_slice(&v);
                Ok(Step::Data)
            }
            Ok(Block::Format(spec, layout)) => {
                self.spec = spec;
                self.format_change = Some(layout);
                Ok(Step::Data)
            }
            Ok(Block::Error(e)) => Err(AudioError::Decode(e)),
            Err(TryRecvError::Empty) => Ok(Step::Pending),
            Err(TryRecvError::Disconnected) => Ok(Step::End),
        }
    }
}

impl Drop for StreamDecoder {
    fn drop(&mut self) {
        (self.close)();
        // Empfänger zuerst weg, damit ein blockiertes `send` endet
        let (_, dummy) = mpsc::sync_channel(1);
        drop(std::mem::replace(&mut self.rx, dummy));
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

type ProbeResult = std::result::Result<(AudioSpec, TrackInfo), String>;

/// Ein Leser für mehrere Dekoder nacheinander (Teilströme).
#[derive(Clone)]
struct SharedReader(Arc<Mutex<Box<dyn Read + Send + Sync>>>);

impl Read for SharedReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .read(buf)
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
    let reader = SharedReader(Arc::new(Mutex::new(reader)));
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
                if tx.send(Block::Samples(std::mem::take(&mut buf))).is_err() {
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
