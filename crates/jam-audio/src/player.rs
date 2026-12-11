//! Wiedergabe-Engine: ein Steuerthread dekodiert und füllt den Ringpuffer, die Ausgabe
//! (Gerät oder Offline) liest ihn lock-frei. Titelwechsel ohne Lücke (gapless).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use jam_core::{AudioSpec, PlayerEvent, PlayerState, TrackId, TrackInfo};
use jam_dsp::{DspDesign, DspSettings};

use crate::convert::Converter;
use crate::decoder::FileDecoder;
use crate::error::{AudioError, Result};
use crate::output::DeviceOutput;
use crate::pipe::{OutputPipe, SharedState};

/// Puffergröße in Sekunden (Vorlauf für lückenlose Übergänge).
const BUFFER_SECONDS: usize = 1;
const POSITION_INTERVAL: Duration = Duration::from_millis(100);
const IDLE_WAIT: Duration = Duration::from_millis(5);

enum Command {
    Load(Vec<PathBuf>),
    Enqueue(Vec<PathBuf>),
    Play,
    Pause,
    Stop,
    Next,
    Seek(Duration),
    Barrier(Sender<()>),
    Shutdown,
}

/// Steuer-Handle der Wiedergabe-Engine.
pub struct Player {
    cmd: Sender<Command>,
    events: Receiver<PlayerEvent>,
    shared: Arc<SharedState>,
    spec: AudioSpec,
    thread: Option<JoinHandle<()>>,
    device: Option<DeviceOutput>,
}

impl Player {
    /// Startet die Engine auf einem Ausgabegerät (`None` = Standardgerät).
    pub fn open_device(device_id: Option<&str>) -> Result<Self> {
        let mut device = DeviceOutput::open(device_id)?;
        let (mut player, pipe) = Self::offline(device.spec());
        device.start(pipe)?;
        player.device = Some(device);
        Ok(player)
    }

    /// Startet die Engine ohne Gerät. Die Ausgabe wird über die zurückgegebene
    /// [`OutputPipe`] gelesen (Offline-Rendering, Tests, Konverter).
    pub fn offline(spec: AudioSpec) -> (Self, OutputPipe) {
        let capacity = spec.sample_rate as usize * usize::from(spec.channels) * BUFFER_SECONDS;
        let (producer, consumer) = rtrb::RingBuffer::new(capacity.max(4096));
        let shared = SharedState::new(spec);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (ev_tx, ev_rx) = mpsc::channel();
        let engine = Engine::new(spec, producer, shared.clone(), ev_tx);
        let thread = std::thread::Builder::new()
            .name("jam-audio-engine".into())
            .spawn(move || engine.run(cmd_rx))
            .expect("Engine-Thread konnte nicht gestartet werden");
        let player = Self {
            cmd: cmd_tx,
            events: ev_rx,
            shared: shared.clone(),
            spec,
            thread: Some(thread),
            device: None,
        };
        (player, OutputPipe::new(consumer, shared, spec))
    }

    /// Ausgabeformat (Gerät bzw. Offline-Format).
    pub fn output_spec(&self) -> AudioSpec {
        self.spec
    }

    /// Empfänger der Engine-Ereignisse.
    pub fn events(&self) -> &Receiver<PlayerEvent> {
        &self.events
    }

    fn send(&self, c: Command) {
        // Ein Fehler bedeutet: Engine beendet – dann gibt es nichts mehr zu steuern.
        let _ = self.cmd.send(c);
    }

    /// Ersetzt die Warteschlange und startet die Wiedergabe mit dem ersten Titel.
    pub fn load(&self, paths: Vec<PathBuf>) {
        self.send(Command::Load(paths));
    }
    /// Hängt Titel an die Warteschlange an (lückenlos nach dem aktuellen Titel).
    pub fn enqueue(&self, paths: Vec<PathBuf>) {
        self.send(Command::Enqueue(paths));
    }
    pub fn play(&self) {
        self.send(Command::Play);
    }
    pub fn pause(&self) {
        self.send(Command::Pause);
    }
    pub fn stop(&self) {
        self.send(Command::Stop);
    }
    pub fn next(&self) {
        self.send(Command::Next);
    }
    pub fn seek(&self, position: Duration) {
        self.send(Command::Seek(position));
    }
    /// Reglerstellung der Lautstärke 0.0–1.0; die Kennlinie steht in [`DspSettings::volume_curve`].
    /// Wirkt sofort (im Ausgabepfad, gleitend).
    pub fn set_volume(&self, volume: f32) {
        self.shared.set_volume(volume);
    }

    /// Setzt Equalizer, Effekte, Lautstärke-Kennlinie und Begrenzer. Wirkt sofort.
    pub fn set_dsp(&self, settings: DspSettings) {
        self.shared
            .set_dsp(DspDesign::new(&settings, self.spec.sample_rate as f32));
    }

    pub fn dsp(&self) -> DspSettings {
        self.shared.dsp_settings()
    }
    pub fn volume(&self) -> f32 {
        self.shared.volume()
    }
    /// Anzahl der Pufferunterläufe seit Start (Diagnose).
    pub fn underruns(&self) -> u64 {
        self.shared.underruns()
    }

    /// Wartet, bis die Engine alle vorher gesendeten Befehle verarbeitet hat.
    pub fn sync(&self) {
        let (tx, rx) = mpsc::channel();
        self.send(Command::Barrier(tx));
        let _ = rx.recv_timeout(Duration::from_secs(10));
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.cmd.send(Command::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.device.take();
    }
}

/// Liest die Ausgabe offline, bis die Warteschlange abgespielt ist. `sink` erhält die Samples.
/// Gibt alle dabei empfangenen Ereignisse zurück.
pub fn render_until_finished(
    player: &Player,
    pipe: &mut OutputPipe,
    idle_timeout: Duration,
    mut sink: impl FnMut(&[f32]),
) -> Result<Vec<PlayerEvent>> {
    let mut buf = vec![0.0f32; 4096 * usize::from(pipe.spec().channels)];
    let mut events = Vec::new();
    let mut last_data = Instant::now();
    loop {
        let n = pipe.pull(&mut buf);
        if n > 0 {
            sink(&buf[..n]);
            last_data = Instant::now();
        }
        while let Ok(ev) = player.events().try_recv() {
            let done = ev == PlayerEvent::QueueFinished;
            events.push(ev);
            if done {
                return Ok(events);
            }
        }
        if n == 0 {
            if last_data.elapsed() > idle_timeout {
                return Err(AudioError::Output(
                    "Zeitüberschreitung beim Offline-Rendering".into(),
                ));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

struct Decoding {
    dec: FileDecoder,
    info: TrackInfo,
}

/// Titelgrenze im Ausgabestrom: ab Sample `at` ist `info` ab Position `offset` hörbar.
#[derive(Clone)]
struct Mark {
    at: u64,
    info: TrackInfo,
    offset: Duration,
    announce: bool,
}

struct Engine {
    spec: AudioSpec,
    ch: usize,
    producer: rtrb::Producer<f32>,
    shared: Arc<SharedState>,
    events: Sender<PlayerEvent>,
    queue: VecDeque<PathBuf>,
    next_id: u64,
    decoding: Option<Decoding>,
    converter: Option<Converter>,
    decoded: Vec<f32>,
    pending: Vec<f32>,
    pending_pos: usize,
    written: u64,
    marks: VecDeque<Mark>,
    audible: Option<Mark>,
    stopped_track: Option<PathBuf>,
    state: PlayerState,
    active: bool,
    last_position: Instant,
}

impl Engine {
    fn new(
        spec: AudioSpec,
        producer: rtrb::Producer<f32>,
        shared: Arc<SharedState>,
        events: Sender<PlayerEvent>,
    ) -> Self {
        Self {
            spec,
            ch: usize::from(spec.channels),
            producer,
            shared,
            events,
            queue: VecDeque::new(),
            next_id: 1,
            decoding: None,
            converter: None,
            decoded: Vec::new(),
            pending: Vec::new(),
            pending_pos: 0,
            written: 0,
            marks: VecDeque::new(),
            audible: None,
            stopped_track: None,
            state: PlayerState::Stopped,
            active: false,
            last_position: Instant::now(),
        }
    }

    fn run(mut self, rx: Receiver<Command>) {
        loop {
            self.fill();
            self.update_audible();
            match rx.recv_timeout(IDLE_WAIT) {
                Ok(cmd) => {
                    if !self.handle(cmd) {
                        return;
                    }
                    while let Ok(cmd) = rx.try_recv() {
                        if !self.handle(cmd) {
                            return;
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn emit(&self, ev: PlayerEvent) {
        let _ = self.events.send(ev);
    }

    fn set_state(&mut self, s: PlayerState) {
        self.shared
            .paused
            .store(s != PlayerState::Playing, Ordering::Release);
        if self.state != s {
            self.state = s;
            self.emit(PlayerEvent::StateChanged(s));
        }
    }

    fn handle(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Load(paths) => {
                self.discard_output();
                self.decoding = None;
                self.converter = None;
                self.audible = None;
                self.queue = paths.into();
                self.start_queue();
            }
            Command::Enqueue(paths) => self.queue.extend(paths),
            Command::Play => match self.state {
                PlayerState::Paused => self.set_state(PlayerState::Playing),
                PlayerState::Stopped => {
                    if let Some(p) = self.stopped_track.take() {
                        self.queue.push_front(p);
                    }
                    self.start_queue();
                }
                PlayerState::Playing => {}
            },
            Command::Pause => {
                if self.state == PlayerState::Playing {
                    self.set_state(PlayerState::Paused);
                }
            }
            Command::Stop => {
                self.rewind_lookahead();
                self.stopped_track = self
                    .audible
                    .as_ref()
                    .map(|m| m.info.path.clone())
                    .or_else(|| self.decoding.as_ref().map(|d| d.info.path.clone()));
                self.discard_output();
                self.decoding = None;
                self.converter = None;
                self.audible = None;
                self.active = false;
                self.set_state(PlayerState::Stopped);
            }
            Command::Next => {
                if self.active {
                    self.rewind_lookahead();
                    self.discard_output();
                    self.decoding = None;
                    self.converter = None;
                    self.audible = None;
                    self.open_next();
                }
            }
            Command::Seek(pos) => self.seek(pos),
            Command::Barrier(tx) => {
                let _ = tx.send(());
            }
            Command::Shutdown => return false,
        }
        true
    }

    fn start_queue(&mut self) {
        self.active = true;
        self.open_next();
        self.set_state(PlayerState::Playing);
    }

    /// Alles bereits Geschriebene wird von der Ausgabe verworfen.
    fn discard_output(&mut self) {
        self.pending.clear();
        self.pending_pos = 0;
        self.marks.clear();
        self.shared
            .discard_until
            .store(self.written, Ordering::Release);
    }

    /// Ist der Decoder dem hörbaren Titel schon voraus (Vorlauf für gapless), wird der
    /// vorausgelesene Titel wieder vorne in die Warteschlange gestellt.
    fn rewind_lookahead(&mut self) {
        let audible_id = self.audible.as_ref().map(|m| m.info.id);
        if let (Some(a), Some(d)) = (audible_id, &self.decoding) {
            if d.info.id != a {
                let d = self.decoding.take().expect("geprüft");
                self.queue.push_front(d.info.path);
            }
        }
    }

    fn open(&mut self, path: PathBuf, id: Option<TrackId>) -> Option<Decoding> {
        let id = id.unwrap_or_else(|| {
            self.next_id += 1;
            TrackId(self.next_id - 1)
        });
        match FileDecoder::open(&path, id) {
            Ok((dec, info)) => Some(Decoding { dec, info }),
            Err(e) => {
                self.emit(PlayerEvent::TrackError {
                    path,
                    message: e.to_string(),
                });
                None
            }
        }
    }

    /// Ausgabeposition (in Samples) hinter allen bereits erzeugten Daten.
    fn write_head(&self) -> u64 {
        self.written + (self.pending.len() - self.pending_pos) as u64
    }

    /// Öffnet den nächsten Titel der Warteschlange und setzt die Titelgrenze.
    fn open_next(&mut self) {
        while let Some(path) = self.queue.pop_front() {
            let Some(d) = self.open(path.clone(), None) else {
                continue;
            };
            let src = d.dec.spec();
            if self.converter.as_ref().map(|c| c.input_spec()) != Some(src) {
                self.flush_converter();
                match Converter::new(src, self.spec) {
                    Ok(c) => self.converter = Some(c),
                    Err(e) => {
                        self.emit(PlayerEvent::TrackError {
                            path,
                            message: e.to_string(),
                        });
                        continue;
                    }
                }
            }
            self.marks.push_back(Mark {
                at: self.write_head(),
                info: d.info.clone(),
                offset: Duration::ZERO,
                announce: true,
            });
            self.decoding = Some(d);
            return;
        }
        // Warteschlange leer: Resampler-Rest ausgeben.
        self.flush_converter();
        self.converter = None;
    }

    fn flush_converter(&mut self) {
        if let Some(c) = self.converter.as_mut() {
            if let Err(e) = c.flush(&mut self.pending) {
                let _ = self.events.send(PlayerEvent::TrackError {
                    path: PathBuf::new(),
                    message: e.to_string(),
                });
            }
        }
    }

    fn seek(&mut self, pos: Duration) {
        let (target, was_audible) = match (&self.audible, self.marks.front()) {
            (Some(a), _) => (a.clone(), true),
            (None, Some(m)) => (m.clone(), false),
            (None, None) => return,
        };
        self.rewind_lookahead();
        if self.decoding.as_ref().map(|d| d.info.id) != Some(target.info.id) {
            if let Some(d) = self.decoding.take() {
                self.queue.push_front(d.info.path);
            }
            self.decoding = self.open(target.info.path.clone(), Some(target.info.id));
        }
        self.discard_output();
        let Some(d) = self.decoding.as_mut() else {
            self.open_next();
            return;
        };
        match d.dec.seek(pos) {
            Ok(reached) => {
                self.converter = Converter::new(d.dec.spec(), self.spec).ok();
                let info = d.info.clone();
                self.marks.push_back(Mark {
                    at: self.written,
                    info,
                    offset: reached,
                    announce: !was_audible,
                });
                self.audible = None;
                self.last_position = Instant::now() - POSITION_INTERVAL;
            }
            Err(_) => {
                // Hinter dem Ende oder nicht suchbar: weiter mit dem nächsten Titel.
                self.decoding = None;
                self.converter = None;
                self.audible = None;
                self.open_next();
            }
        }
    }

    /// Dekodiert und schreibt, bis der Ringpuffer voll ist oder nichts mehr zu tun ist.
    fn fill(&mut self) {
        loop {
            if self.pending_pos < self.pending.len() {
                let free = self.producer.slots() / self.ch * self.ch;
                let n = free.min(self.pending.len() - self.pending_pos);
                if n == 0 {
                    return;
                }
                let (done, _) = self
                    .producer
                    .push_partial_slice(&self.pending[self.pending_pos..self.pending_pos + n]);
                let done = done.len();
                self.pending_pos += done;
                self.written += done as u64;
                if self.pending_pos < self.pending.len() {
                    return;
                }
            }
            self.pending.clear();
            self.pending_pos = 0;

            if self.state == PlayerState::Stopped {
                return;
            }
            let Some(d) = self.decoding.as_mut() else {
                return;
            };
            self.decoded.clear();
            match d.dec.decode_next(&mut self.decoded) {
                Ok(true) => {
                    if let Some(c) = self.converter.as_mut() {
                        if let Err(e) = c.process(&self.decoded, &mut self.pending) {
                            let path = d.info.path.clone();
                            self.emit(PlayerEvent::TrackError {
                                path,
                                message: e.to_string(),
                            });
                            self.decoding = None;
                            self.open_next();
                        }
                    }
                }
                Ok(false) => {
                    self.decoding = None;
                    self.open_next();
                }
                Err(e) => {
                    let path = d.info.path.clone();
                    self.emit(PlayerEvent::TrackError {
                        path,
                        message: e.to_string(),
                    });
                    self.decoding = None;
                    self.open_next();
                }
            }
        }
    }

    fn update_audible(&mut self) {
        let consumed = self.shared.consumed.load(Ordering::Acquire);
        while self.marks.front().is_some_and(|m| m.at <= consumed) {
            let m = self.marks.pop_front().expect("geprüft");
            if m.announce {
                self.emit(PlayerEvent::TrackStarted(m.info.clone()));
            }
            self.audible = Some(m);
            self.last_position = Instant::now() - POSITION_INTERVAL;
        }
        if let Some(a) = &self.audible {
            if self.state == PlayerState::Playing
                && self.last_position.elapsed() >= POSITION_INTERVAL
            {
                let frames = self.spec.frames_of(consumed.saturating_sub(a.at));
                let mut position = a.offset + self.spec.duration_of_frames(frames);
                if let Some(d) = a.info.duration {
                    position = position.min(d);
                }
                self.emit(PlayerEvent::Position {
                    track: a.info.id,
                    position,
                    duration: a.info.duration,
                });
                self.last_position = Instant::now();
            }
        }
        let drained = self.decoding.is_none()
            && self.queue.is_empty()
            && self.pending_pos >= self.pending.len()
            && self.marks.is_empty()
            && consumed >= self.written;
        if self.active && self.state == PlayerState::Playing && drained {
            self.active = false;
            self.stopped_track = None;
            self.audible = None;
            self.emit(PlayerEvent::QueueFinished);
            self.set_state(PlayerState::Stopped);
        }
    }
}
