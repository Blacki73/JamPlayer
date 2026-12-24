//! Wiedergabe-Engine: ein Steuerthread dekodiert und füllt den Ringpuffer, die Ausgabe
//! (Gerät oder Offline) liest ihn lock-frei. Titelwechsel ohne Lücke (gapless).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use jam_core::channels::output_layout;
use jam_core::{
    AudioSpec, OutputOrder, PlaybackSettings, PlayerEvent, PlayerState, Speaker, TrackId,
    TrackInfo, TrackSource,
};
use jam_dsp::stretch::TempoPitch;
use jam_dsp::{DspDesign, DspSettings};

use crate::convert::Converter;
use crate::decoder::FileDecoder;
use crate::error::{AudioError, Result};
use crate::output::DeviceOutput;
use crate::pipe::{OutputPipe, SharedState};
use crate::stream::{is_stream_url, Step, StreamDecoder, StreamOpener};
use crate::transitions::{Crossfader, TrackShaper};

/// Puffergröße in Sekunden (Vorlauf für lückenlose Übergänge).
const BUFFER_SECONDS: usize = 1;
const POSITION_INTERVAL: Duration = Duration::from_millis(100);
const IDLE_WAIT: Duration = Duration::from_millis(5);
/// Längere Stille gilt nicht mehr als Titelende (Stilleentferner).
const SILENCE_HOLD_CAP_SECONDS: usize = 30;

enum Command {
    Load(Vec<TrackSource>),
    Enqueue(Vec<TrackSource>),
    SetQueue(Vec<TrackSource>),
    Play,
    Pause,
    Stop,
    Next,
    Seek(Duration),
    SetPlayback(PlaybackSettings),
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
    /// Stummer Ausgabeweg ([`Player::open_silent`]): Haltesignal und Lesethread.
    silent: Option<(Arc<std::sync::atomic::AtomicBool>, JoinHandle<()>)>,
    /// Zuletzt gesetzte Wiedergabeeinstellungen (für [`Player::playback`]).
    playback: std::sync::Mutex<PlaybackSettings>,
    /// Öffnet Netzadressen (Y1).
    opener: OpenerSlot,
}

impl Player {
    /// Startet die Engine auf einem Ausgabegerät (`None` = Standardgerät).
    pub fn open_device(device_id: Option<&str>) -> Result<Self> {
        let mut device = DeviceOutput::open(device_id)?;
        let (mut player, pipe) = Self::offline_with_order(device.spec(), OutputOrder::Alsa);
        player.shared.set_dop_output(device.dop_format());
        device.start(pipe)?;
        player.device = Some(device);
        Ok(player)
    }

    /// Startet die Engine mit einem stummen Ausgabeweg (ohne Audiogerät): Ein Thread liest
    /// die Ausgabe im Echtzeittakt und verwirft sie. Wiedergabe, Position und Titelwechsel
    /// verhalten sich wie mit Gerät, nur ohne Ton (Smoke-Tests, Rechner ohne Audio).
    pub fn open_silent(spec: AudioSpec) -> Self {
        let (mut player, mut pipe) = Self::offline(spec);
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        let ch = usize::from(spec.channels.max(1));
        let thread = std::thread::Builder::new()
            .name("jam-audio-silent".into())
            .spawn(move || {
                let mut buf = vec![0.0f32; 8192 * ch];
                let start = Instant::now();
                let mut frames: u64 = 0;
                while !flag.load(Ordering::Acquire) {
                    // so viele Frames lesen, wie seit dem Start in Echtzeit fällig sind
                    let due = start.elapsed().as_micros() as u64 * u64::from(spec.sample_rate)
                        / 1_000_000;
                    let want = (due.saturating_sub(frames) as usize).min(8192);
                    if want > 0 {
                        // ohne Daten (Pause/Stopp) läuft die Uhr weiter
                        pipe.pull(&mut buf[..want * ch]);
                        frames += want as u64;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            })
            .expect("Ausgabethread konnte nicht gestartet werden");
        player.silent = Some((stop, thread));
        player
    }

    /// Öffner für Netzadressen (`http://`, `https://`; Y1). Ohne ihn melden solche Quellen
    /// einen Fehler.
    pub fn set_stream_opener(&self, opener: Arc<dyn StreamOpener>) {
        *self
            .opener
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(opener);
    }

    /// `true` bei stummem Ausgabeweg ([`Player::open_silent`]).
    pub fn is_silent(&self) -> bool {
        self.silent.is_some()
    }

    /// Startet die Engine ohne Gerät. Die Ausgabe wird über die zurückgegebene
    /// [`OutputPipe`] gelesen (Offline-Rendering, Tests, Konverter).
    pub fn offline(spec: AudioSpec) -> (Self, OutputPipe) {
        Self::offline_with_order(spec, OutputOrder::Wave)
    }

    /// Wie [`Player::offline`], mit gewählter Kanalreihenfolge der Ausgabe.
    pub fn offline_with_order(spec: AudioSpec, order: OutputOrder) -> (Self, OutputPipe) {
        let capacity = spec.sample_rate as usize * usize::from(spec.channels) * BUFFER_SECONDS;
        let (producer, consumer) = rtrb::RingBuffer::new(capacity.max(4096));
        let shared = SharedState::new(spec);
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (ev_tx, ev_rx) = mpsc::channel();
        let opener: OpenerSlot = Arc::default();
        let mut engine = Engine::new(
            spec,
            output_layout(spec.channels, order),
            producer,
            shared.clone(),
            ev_tx,
        );
        engine.opener = opener.clone();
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
            silent: None,
            playback: std::sync::Mutex::new(PlaybackSettings::default()),
            opener,
        };
        (player, OutputPipe::new(consumer, shared, spec))
    }

    /// Ausgabe nimmt DoP-Wörter unverändert an (H5; beim Gerät aus dessen Sampleformat, offline
    /// vom Aufrufer gesetzt). Wirkt ab dem nächsten geöffneten DSD-Titel.
    pub fn set_dop_output(&self, format: Option<crate::dop::DopFormat>) {
        self.shared.set_dop_output(format);
    }

    /// Abgriff der Ausgabe für die Visualisierung (nach der Klangbearbeitung, vor der
    /// Lautstärke; `skin-visual.md`, U4).
    pub fn visual(&self) -> &crate::vis::VisTap {
        &self.shared.vis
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
    /// Ersetzt alles und spielt die Quellen ab (Dateien oder Abschnitte).
    pub fn load<S: Into<TrackSource>>(&self, items: impl IntoIterator<Item = S>) {
        self.send(Command::Load(items.into_iter().map(Into::into).collect()));
    }
    /// Hängt Titel an die Warteschlange an (lückenlos nach dem aktuellen Titel).
    pub fn enqueue<S: Into<TrackSource>>(&self, items: impl IntoIterator<Item = S>) {
        self.send(Command::Enqueue(
            items.into_iter().map(Into::into).collect(),
        ));
    }

    /// Ersetzt die noch nicht geöffneten Titel der Warteschlange (der laufende und ein bereits
    /// für den lückenlosen Übergang vorgelesener Titel bleiben).
    pub fn set_queue<S: Into<TrackSource>>(&self, items: impl IntoIterator<Item = S>) {
        self.send(Command::SetQueue(
            items.into_iter().map(Into::into).collect(),
        ));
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

    /// Setzt ReplayGain, Überblendung, Pausen, Stilleentferner und Ein-/Ausblendzeiten.
    /// Eine geänderte ReplayGain-Einstellung wirkt sofort (Neuberechnung ab aktueller Position).
    pub fn set_playback(&self, settings: PlaybackSettings) {
        if let Ok(mut p) = self.playback.lock() {
            *p = settings;
        }
        self.shared
            .set_fades(settings.pause_fade_ms, settings.declick_ms);
        self.send(Command::SetPlayback(settings));
    }
    pub fn volume(&self) -> f32 {
        self.shared.volume()
    }

    pub fn playback(&self) -> PlaybackSettings {
        self.playback.lock().map(|p| *p).unwrap_or_default()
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
        if let Some((stop, t)) = self.silent.take() {
            stop.store(true, Ordering::Release);
            let _ = t.join();
        }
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

/// Gemeinsamer Zugriff auf den [`StreamOpener`] (Player setzt, Engine liest).
type OpenerSlot = Arc<std::sync::Mutex<Option<Arc<dyn StreamOpener>>>>;

/// Dekoder einer Datei oder eines Netzstroms (Y1).
enum Dec {
    File(FileDecoder),
    Stream(StreamDecoder),
}

impl Dec {
    fn spec(&self) -> AudioSpec {
        match self {
            Dec::File(d) => d.spec(),
            Dec::Stream(d) => d.spec(),
        }
    }

    /// H2: Eine Panik im Dekoder (eigener Code oder Fremd-Crate) wird zum Dekodierfehler;
    /// die Engine überspringt den Titel wie bei jedem anderen Fehler.
    fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<Step> {
        jam_core::guard_result("Dekoder", || match self {
            Dec::File(d) => d
                .decode_next(out)
                .map(|more| if more { Step::Data } else { Step::End }),
            Dec::Stream(d) => d.decode_next(out),
        })
    }

    fn seek_frame(&mut self, target: u64) -> Result<u64> {
        jam_core::guard_result("Dekoder (Spulen)", || match self {
            Dec::File(d) => d.seek_frame(target),
            Dec::Stream(d) => d.seek_frame(target),
        })
    }

    /// Spulen möglich (Dateien immer, Netzströme nur mit spulbarer Quelle, Y5)?
    fn seekable(&self) -> bool {
        match self {
            Dec::File(_) => true,
            Dec::Stream(d) => d.seekable(),
        }
    }
}

/// Netzstrom im Aufbau (Y2, Antwort 273): Verbinden und Formaterkennung laufen in einem
/// eigenen Thread, die Engine bleibt bedienbar.
struct Connecting {
    source: TrackSource,
    rx: Receiver<crate::error::Result<(StreamDecoder, TrackInfo)>>,
}

struct Decoding {
    dec: Dec,
    info: TrackInfo,
    /// Abschnitt in Frames der Quelle; `frame` = nächstes zu dekodierendes Frame.
    start_frame: u64,
    end_frame: Option<u64>,
    frame: u64,
    /// DSD als DoP (H5)
    dop: bool,
}

/// Titelgrenze im Ausgabestrom: ab Sample `at` ist `info` ab Position `offset` hörbar.
#[derive(Clone)]
struct Mark {
    at: u64,
    info: TrackInfo,
    offset: Duration,
    announce: bool,
    /// Wiedergabefaktor (Tempo · Geschwindigkeit) für die Positionsberechnung.
    rate: f64,
}

impl Mark {
    fn position(&self, spec: AudioSpec, consumed: u64) -> Duration {
        let frames = spec.frames_of(consumed.saturating_sub(self.at));
        self.offset + spec.duration_of_frames(frames).mul_f64(self.rate)
    }
}

struct Engine {
    spec: AudioSpec,
    out_layout: Vec<Speaker>,
    ch: usize,
    producer: rtrb::Producer<f32>,
    shared: Arc<SharedState>,
    events: Sender<PlayerEvent>,
    settings: PlaybackSettings,
    queue: VecDeque<TrackSource>,
    next_id: u64,
    decoding: Option<Decoding>,
    connecting: Option<Connecting>,
    /// Spulziel, das während des Verbindungsaufbaus kam (Y5: Fortsetzen einer Folge)
    pending_seek: Option<Duration>,
    converter: Option<Converter>,
    shaper: Option<TrackShaper>,
    stretch: Option<TempoPitch>,
    xfade: Crossfader,
    decoded: Vec<f32>,
    converted: Vec<f32>,
    stretched: Vec<f32>,
    shaped: Vec<f32>,
    pending: Vec<f32>,
    pending_pos: usize,
    written: u64,
    marks: VecDeque<Mark>,
    /// Hörposition von Netzströmen (BUG-045): ab Ausgabe-Sample `.0` sind die Bytes bis `.1`
    /// hörbar; `.2` meldet es dem Öffner
    byte_marks: VecDeque<(u64, u64, crate::stream::PlayedFn)>,
    audible: Option<Mark>,
    stopped_track: Option<TrackSource>,
    state: PlayerState,
    active: bool,
    last_position: Instant,
    opener: OpenerSlot,
}

impl Engine {
    fn new(
        spec: AudioSpec,
        out_layout: Vec<Speaker>,
        producer: rtrb::Producer<f32>,
        shared: Arc<SharedState>,
        events: Sender<PlayerEvent>,
    ) -> Self {
        let settings = PlaybackSettings::default();
        let ch = usize::from(spec.channels);
        Self {
            spec,
            out_layout,
            ch,
            producer,
            shared,
            events,
            xfade: Crossfader::new(Self::ms_samples(spec, settings.crossfade_ms), ch),
            settings,
            queue: VecDeque::new(),
            next_id: 1,
            decoding: None,
            connecting: None,
            pending_seek: None,
            converter: None,
            shaper: None,
            stretch: None,
            decoded: Vec::new(),
            converted: Vec::new(),
            stretched: Vec::new(),
            shaped: Vec::new(),
            pending: Vec::new(),
            pending_pos: 0,
            written: 0,
            marks: VecDeque::new(),
            byte_marks: VecDeque::new(),
            audible: None,
            stopped_track: None,
            state: PlayerState::Stopped,
            active: false,
            last_position: Instant::now(),
            opener: Arc::default(),
        }
    }

    fn ms_samples(spec: AudioSpec, ms: u32) -> usize {
        (u64::from(ms) * u64::from(spec.sample_rate) / 1000) as usize * usize::from(spec.channels)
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
            Command::Load(items) => {
                self.reset_pipeline();
                self.decoding = None;
                self.connecting = None;
                self.pending_seek = None;
                self.queue = items.into();
                self.start_queue();
            }
            Command::Enqueue(items) => {
                self.queue.extend(items);
                self.resume_queue();
            }
            Command::SetQueue(items) => {
                self.queue = items.into();
                self.resume_queue();
            }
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
                    .map(|m| m.info.source())
                    .or_else(|| self.decoding.as_ref().map(|d| d.info.source()))
                    .or_else(|| self.connecting.as_ref().map(|c| c.source.clone()));
                self.reset_pipeline();
                self.decoding = None;
                self.connecting = None;
                self.pending_seek = None;
                self.active = false;
                self.set_state(PlayerState::Stopped);
            }
            Command::Next => {
                if self.active {
                    self.rewind_lookahead();
                    self.reset_pipeline();
                    self.decoding = None;
                    self.connecting = None;
                    self.pending_seek = None;
                    self.advance();
                }
            }
            Command::Seek(pos) => self.seek(pos),
            Command::SetPlayback(s) => {
                let rg_changed = s.replay_gain != self.settings.replay_gain
                    || s.channels != self.settings.channels
                    || s.stretch_differs(&self.settings);
                self.settings = s;
                self.xfade
                    .set_len(Self::ms_samples(self.spec, s.crossfade_ms));
                if rg_changed && self.state != PlayerState::Stopped {
                    if let Some(pos) = self.audible_position() {
                        self.seek(pos);
                    }
                }
            }
            Command::Barrier(tx) => {
                let _ = tx.send(());
            }
            Command::Shutdown => return false,
        }
        true
    }

    /// Der Decoder war schon am Ende der Warteschlange, die Ausgabe läuft aber noch: neu
    /// eingereihte Titel direkt anschließen.
    fn resume_queue(&mut self) {
        if self.active
            && self.decoding.is_none()
            && self.connecting.is_none()
            && self.state != PlayerState::Stopped
        {
            self.advance();
        }
    }

    fn start_queue(&mut self) {
        self.active = true;
        self.advance();
        self.set_state(PlayerState::Playing);
    }

    /// Verwirft alles Geschriebene und Zwischengespeicherte (Seek, Stopp, Weiter, Laden).
    fn reset_pipeline(&mut self) {
        self.pending.clear();
        self.pending_pos = 0;
        self.marks.clear();
        self.byte_marks.clear();
        self.audible = None;
        self.converter = None;
        self.shaper = None;
        self.stretch = None;
        self.xfade.clear();
        self.shared
            .discard_until
            .store(self.written, Ordering::Release);
        self.mark_dop(false, self.written);
    }

    /// DoP-Bereich der Ausgabe ab Sample `at` öffnen bzw. dort schließen (H5).
    fn mark_dop(&self, dop: bool, at: u64) {
        let open = self.shared.dop_until.load(Ordering::Acquire) == u64::MAX;
        match (dop, open) {
            (true, false) => {
                self.shared.dop_until.store(u64::MAX, Ordering::Release);
                self.shared.dop_from.store(at, Ordering::Release);
            }
            (false, true) => self.shared.dop_until.store(at, Ordering::Release),
            _ => {}
        }
    }

    /// Ist der Decoder dem hörbaren Titel schon voraus (Vorlauf für gapless), wird der
    /// vorausgelesene Titel wieder vorne in die Warteschlange gestellt.
    fn rewind_lookahead(&mut self) {
        let audible_id = self.audible.as_ref().map(|m| m.info.id);
        // ein Strom im Aufbau ist nie hörbar: vorne wieder einreihen
        if audible_id.is_some() {
            if let Some(c) = self.connecting.take() {
                self.queue.push_front(c.source);
            }
        }
        if let (Some(a), Some(d)) = (audible_id, &self.decoding) {
            if d.info.id != a {
                let d = self.decoding.take().expect("geprüft");
                self.queue.push_front(d.info.source());
            }
        }
    }

    fn open(&mut self, source: TrackSource, id: Option<TrackId>) -> Option<Decoding> {
        let id = id.unwrap_or_else(|| {
            self.next_id += 1;
            TrackId(self.next_id - 1)
        });
        match self.open_source(&source, id) {
            Ok(d) => Some(d),
            Err(e) => {
                self.emit(PlayerEvent::TrackError {
                    path: source.path,
                    tag: source.tag,
                    message: e.to_string(),
                });
                None
            }
        }
    }

    fn open_source(&self, source: &TrackSource, id: TrackId) -> crate::error::Result<Decoding> {
        if is_stream_url(&source.path) {
            return Err(AudioError::Unsupported(
                "Netzstrom: nur über die Warteschlange".into(),
            ));
        }
        if let Some(r) = self.try_dop(source, id) {
            let (d, info) = r?;
            let mut dec = Self::decoding_of(source, Dec::File(d), info)?;
            dec.dop = true;
            return Ok(dec);
        }
        let (d, info) =
            jam_core::guard_result("Dekoder (Öffnen)", || FileDecoder::open(&source.path, id))?;
        Self::decoding_of(source, Dec::File(d), info)
    }

    /// DSD als DoP (H5), wenn eingeschaltet und alles passt: Lautstärke 100 %, keine
    /// Klangbearbeitung, keine Blenden/Mischung, Gerät mit Ganzzahlformat und passender Rate.
    fn try_dop(
        &self,
        source: &TrackSource,
        id: TrackId,
    ) -> Option<crate::error::Result<(FileDecoder, TrackInfo)>> {
        let enabled = crate::formats::options().dsd_dop;
        if !enabled || jam_tags::dsd::sniff_file(&source.path).is_none() {
            return None;
        }
        let format = self.shared.dop_output();
        let c = crate::dop::Conditions {
            enabled,
            volume: self.shared.volume(),
            dsp_off: crate::dop::dsp_off(&self.shared.dsp_settings()),
            mixing_off: crate::dop::mixing_off(&self.settings),
            device: crate::dop::DeviceCaps {
                rate_ok: true,
                format,
            },
        };
        let format = crate::dop::check(&c).ok()?;
        jam_core::guard_result("Dekoder (Öffnen)", || {
            FileDecoder::open_dop(&source.path, id, self.spec, format)
                .unwrap_or_else(|| Err(AudioError::Unsupported("DoP".into())))
        })
        .map(Ok)
        .ok()
    }

    /// Abschnitt, Startposition und Länge zu einem geöffneten Dekoder.
    fn decoding_of(
        source: &TrackSource,
        mut dec: Dec,
        mut info: TrackInfo,
    ) -> crate::error::Result<Decoding> {
        let spec = dec.spec();
        let start_frame = spec.nearest_frame(source.start);
        let end_frame = source.end.map(|e| spec.nearest_frame(e));
        if end_frame.is_some_and(|e| e <= start_frame) {
            return Err(AudioError::Unsupported("leerer Abschnitt".into()));
        }
        let frame = if start_frame > 0 {
            dec.seek_frame(start_frame)?
        } else {
            0
        };
        info.start = source.start;
        info.end = source.end;
        info.tag = source.tag;
        info.duration = match end_frame {
            Some(e) => Some(spec.duration_of_frames(e - start_frame)),
            None => info
                .duration
                .map(|d| d.saturating_sub(spec.duration_of_frames(start_frame))),
        };
        Ok(Decoding {
            dec,
            info,
            start_frame,
            end_frame,
            frame,
            dop: false,
        })
    }

    fn make_converter(&self, d: &Decoding) -> crate::error::Result<Converter> {
        self.converter_for(d.dec.spec(), &d.info.channel_layout)
    }

    fn converter_for(
        &self,
        spec: AudioSpec,
        layout: &[Speaker],
    ) -> crate::error::Result<Converter> {
        Converter::with_layouts(
            spec,
            layout,
            self.spec,
            &self.out_layout,
            &self.settings.channels,
        )
    }

    fn new_shaper(&self, info: &TrackInfo, trim_start: bool) -> TrackShaper {
        let gain = self.settings.replay_gain.gain(&info.replay_gain);
        let thr = self
            .settings
            .silence
            .enabled
            .then(|| 10f32.powf(self.settings.silence.threshold_db / 20.0));
        let cap = SILENCE_HOLD_CAP_SECONDS * self.spec.sample_rate as usize * self.ch;
        let mut s = TrackShaper::new(self.ch, gain, thr, cap);
        if !trim_start {
            s = s.without_start_trim();
        }
        s
    }

    /// Ausgabeposition (in Samples) hinter allen bereits erzeugten Daten.
    fn write_head(&self) -> u64 {
        self.written + (self.pending.len() - self.pending_pos) as u64
    }

    fn current_rate(&self) -> f64 {
        if self.stretch.is_some() {
            TempoPitch::rate(self.settings.tempo, self.settings.speed)
        } else {
            1.0
        }
    }

    fn ensure_stretch(&mut self) {
        let s = &self.settings;
        if self.stretch.is_none() && !TempoPitch::is_neutral(s.tempo, s.pitch_semitones, s.speed) {
            self.stretch = Some(TempoPitch::new(
                self.spec.sample_rate as f32,
                self.ch,
                s.tempo,
                s.pitch_semitones,
                s.speed,
            ));
        }
    }

    /// Schickt konvertierte Daten durch Tempo/Tonhöhe, Shaper (Verstärkung, Stille) und
    /// Überblendung.
    fn emit_converted(&mut self) {
        if self.converted.is_empty() {
            return;
        }
        let mut buf = std::mem::take(&mut self.converted);
        if let Some(st) = self.stretch.as_mut() {
            let mut out = std::mem::take(&mut self.stretched);
            out.clear();
            st.process(&buf, &mut out);
            self.emit_shaped(&mut out);
            self.stretched = out;
        } else {
            self.emit_shaped(&mut buf);
        }
        buf.clear();
        self.converted = buf;
    }

    fn emit_shaped(&mut self, buf: &mut [f32]) {
        if buf.is_empty() {
            return;
        }
        self.shaped.clear();
        match self.shaper.as_mut() {
            Some(sh) => sh.process(buf, &mut self.shaped),
            None => self.shaped.extend_from_slice(buf),
        }
        self.xfade.push(&mut self.shaped, &mut self.pending);
    }

    /// Titelwechsel: nächsten abspielbaren Titel öffnen, Übergang (lückenlos, Pause oder
    /// Überblendung) herstellen und die Titelgrenze setzen.
    fn advance(&mut self) {
        let next = loop {
            match self.queue.pop_front() {
                None => break None,
                Some(source) => {
                    // Netzstrom (Y1/Y2): im Hintergrund verbinden, danach `continue_with`
                    if is_stream_url(&source.path) {
                        if self.start_connect(source) {
                            return;
                        }
                        continue;
                    }
                    if let Some(d) = self.open(source, None) {
                        break Some(d);
                    }
                }
            }
        };
        self.continue_with(next);
    }

    /// Verbinden mit einem Netzstrom anstoßen; `false`, wenn es nicht geht (Fehler gemeldet).
    fn start_connect(&mut self, source: TrackSource) -> bool {
        let opener = self
            .opener
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let Some(opener) = opener else {
            self.emit(PlayerEvent::TrackError {
                path: source.path,
                tag: source.tag,
                message: "Netzadressen nicht verfügbar".into(),
            });
            return false;
        };
        self.next_id += 1;
        let id = TrackId(self.next_id - 1);
        let (tx, rx) = mpsc::channel();
        let url = source.path.to_string_lossy().into_owned();
        let tag = source.tag;
        let spawned = std::thread::Builder::new()
            .name("jam-audio-connect".into())
            .spawn(move || {
                let _ = tx.send(StreamDecoder::open(opener.as_ref(), &url, tag, id));
            });
        if let Err(e) = spawned {
            self.emit(PlayerEvent::TrackError {
                path: source.path,
                tag: source.tag,
                message: e.to_string(),
            });
            return false;
        }
        self.connecting = Some(Connecting { source, rx });
        true
    }

    /// Strom im Aufbau fertig? Dann weiter wie beim Titelwechsel; `true`, wenn jetzt
    /// dekodiert wird.
    fn poll_connect(&mut self) -> bool {
        let Some(c) = &self.connecting else {
            return false;
        };
        let result = match c.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(AudioError::Decode("Verbindungsaufbau abgebrochen".into()))
            }
        };
        let source = self.connecting.take().expect("geprüft").source;
        match result.and_then(|(d, info)| Self::decoding_of(&source, Dec::Stream(d), info)) {
            Ok(d) => {
                self.continue_with(Some(d));
                if let Some(p) = self.pending_seek.take() {
                    self.seek(p);
                }
            }
            Err(e) => {
                self.emit(PlayerEvent::TrackError {
                    path: source.path,
                    tag: source.tag,
                    message: e.to_string(),
                });
                self.advance();
            }
        }
        self.decoding.is_some()
    }

    /// Übergang zum geöffneten Titel `next` (bzw. Ende der Warteschlange).
    fn continue_with(&mut self, next: Option<Decoding>) {
        // Resampler-Rest gehört noch zum alten Titel, wenn sich das Format ändert.
        let reusable = match (&self.converter, &next) {
            (Some(c), Some(d)) => c.accepts(d.dec.spec(), &d.info.channel_layout),
            _ => false,
        };
        if !reusable {
            if let Some(c) = self.converter.as_mut() {
                if let Err(e) = c.flush(&mut self.converted) {
                    let _ = self.events.send(PlayerEvent::TrackError {
                        path: PathBuf::new(),
                        tag: 0,
                        message: e.to_string(),
                    });
                }
            }
            self.emit_converted();
            self.converter = None;
        }
        if next.is_none() {
            if let Some(mut st) = self.stretch.take() {
                let mut tail = Vec::new();
                st.flush(&mut tail);
                self.emit_shaped(&mut tail);
            }
        }
        if let Some(sh) = self.shaper.as_mut() {
            sh.finish();
        }
        self.shaper = None;

        let Some(d) = next else {
            self.xfade.flush(&mut self.pending);
            return;
        };
        if self.converter.is_none() {
            match self.make_converter(&d) {
                Ok(c) => self.converter = Some(c),
                Err(e) => {
                    self.emit(PlayerEvent::TrackError {
                        path: d.info.path.clone(),
                        tag: d.info.tag,
                        message: e.to_string(),
                    });
                    self.advance();
                    return;
                }
            }
        }
        let had_previous = self.marks.back().is_some() || self.audible.is_some();
        if had_previous {
            if self.xfade.enabled() {
                self.xfade.track_ended_with_next(&mut self.pending);
            } else {
                self.xfade.flush(&mut self.pending);
                let gap = Self::ms_samples(self.spec, self.settings.gap_ms);
                self.pending.extend(std::iter::repeat_n(0.0, gap));
            }
        }
        self.shaper = Some(self.new_shaper(&d.info, true));
        self.ensure_stretch();
        self.mark_dop(d.dop, self.write_head());
        self.emit(PlayerEvent::TrackOpened {
            track: d.info.id,
            tag: d.info.tag,
        });
        self.marks.push_back(Mark {
            at: self.write_head(),
            info: d.info.clone(),
            offset: Duration::ZERO,
            announce: true,
            rate: self.current_rate(),
        });
        self.decoding = Some(d);
    }

    /// Aktuelle hörbare Position.
    fn audible_position(&self) -> Option<Duration> {
        let a = self.audible.as_ref()?;
        let consumed = self.shared.consumed.load(Ordering::Acquire);
        Some(a.position(self.spec, consumed))
    }

    fn seek(&mut self, pos: Duration) {
        let (target, was_audible) = match (&self.audible, self.marks.front()) {
            (Some(a), _) => (a.clone(), true),
            (None, Some(m)) => (m.clone(), false),
            (None, None) => {
                // Strom im Aufbau (Y5): nach dem Verbinden spulen
                if self.connecting.is_some() {
                    self.pending_seek = Some(pos);
                }
                return;
            }
        };
        // Netzstrom: Spulen nur mit spulbarer Quelle, die gerade dekodiert wird (Y1/Y5)
        if is_stream_url(&target.info.path)
            && !self
                .decoding
                .as_ref()
                .is_some_and(|d| d.info.id == target.info.id && d.dec.seekable())
        {
            return;
        }
        self.rewind_lookahead();
        if self.decoding.as_ref().map(|d| d.info.id) != Some(target.info.id) {
            if let Some(d) = self.decoding.take() {
                self.queue.push_front(d.info.source());
            }
            self.decoding = self.open(target.info.source(), Some(target.info.id));
        }
        self.reset_pipeline();
        let Some(d) = self.decoding.as_mut() else {
            self.advance();
            return;
        };
        let spec = d.dec.spec();
        let target_frame = d.start_frame + spec.nearest_frame(pos);
        let result = if d.end_frame.is_some_and(|e| target_frame >= e) {
            Err(AudioError::Decode("hinter dem Abschnittsende".into()))
        } else {
            d.dec.seek_frame(target_frame)
        };
        match result {
            Ok(frame) => {
                d.frame = frame;
                let reached = spec.duration_of_frames(frame.saturating_sub(d.start_frame));
                let info = d.info.clone();
                self.converter = self.converter_for(spec, &info.channel_layout).ok();
                self.shaper = Some(self.new_shaper(&info, false));
                self.ensure_stretch();
                let dop = self.decoding.as_ref().is_some_and(|d| d.dop);
                self.mark_dop(dop, self.written);
                self.marks.push_back(Mark {
                    at: self.written,
                    info,
                    offset: reached,
                    announce: !was_audible,
                    rate: self.current_rate(),
                });
                self.last_position = Instant::now() - POSITION_INTERVAL;
            }
            Err(_) => {
                // Hinter dem Ende oder nicht suchbar: weiter mit dem nächsten Titel.
                self.decoding = None;
                self.advance();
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
            if self.decoding.is_none() && !self.poll_connect() {
                // Ende des Vorgängers schon geschrieben?
                if self.pending_pos < self.pending.len() {
                    continue;
                }
                return;
            }
            let Some(d) = self.decoding.as_mut() else {
                return;
            };
            self.decoded.clear();
            let result = match d.dec.decode_next(&mut self.decoded) {
                // Netzpuffer leer: später wieder versuchen
                Ok(Step::Pending) => return,
                Ok(step) => Ok(step == Step::Data),
                Err(e) => Err(e),
            };
            // neuer Teilstrom mit anderem Format (Y2): Konverter neu
            if let Dec::Stream(s) = &mut d.dec {
                if let Some(layout) = s.take_format_change() {
                    let spec = s.spec();
                    d.info.source_spec = spec;
                    d.info.channel_layout = layout.clone();
                    if let Some(c) = self.converter.as_mut() {
                        let _ = c.flush(&mut self.converted);
                    }
                    self.emit_converted();
                    self.converter = self.converter_for(spec, &layout).ok();
                    continue;
                }
            }
            let path = d.info.path.clone();
            let tag = d.info.tag;
            let mut section_end = false;
            if let Ok(true) = result {
                let src_ch = usize::from(d.dec.spec().channels);
                let mut n = (self.decoded.len() / src_ch) as u64;
                if let Some(end) = d.end_frame {
                    let left = end.saturating_sub(d.frame);
                    if n >= left {
                        n = left;
                        self.decoded.truncate(left as usize * src_ch);
                        section_end = true;
                    }
                }
                d.frame += n;
            }
            match result {
                Ok(true) => {
                    let r = match self.converter.as_mut() {
                        Some(c) => c.process(&self.decoded, &mut self.converted),
                        None => Ok(()),
                    };
                    match r {
                        Ok(()) => {
                            self.emit_converted();
                            let played = match self.decoding.as_mut().map(|d| &mut d.dec) {
                                Some(Dec::Stream(s)) => s.take_played(),
                                _ => None,
                            };
                            if let Some((bytes, f)) = played {
                                let at = self.write_head();
                                self.byte_marks.push_back((at, bytes, f));
                            }
                            if section_end {
                                self.decoding = None;
                                self.advance();
                            }
                        }
                        Err(e) => {
                            self.emit(PlayerEvent::TrackError {
                                path,
                                tag,
                                message: e.to_string(),
                            });
                            self.decoding = None;
                            self.advance();
                        }
                    }
                }
                Ok(false) => {
                    self.decoding = None;
                    self.advance();
                }
                Err(e) => {
                    self.emit(PlayerEvent::TrackError {
                        path,
                        tag,
                        message: e.to_string(),
                    });
                    self.decoding = None;
                    self.advance();
                }
            }
        }
    }

    fn update_audible(&mut self) {
        let consumed = self.shared.consumed.load(Ordering::Acquire);
        while self.byte_marks.front().is_some_and(|m| m.0 <= consumed) {
            let (_, bytes, f) = self.byte_marks.pop_front().expect("geprüft");
            f(bytes);
        }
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
                let mut position = a.position(self.spec, consumed);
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
            && self.connecting.is_none()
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
