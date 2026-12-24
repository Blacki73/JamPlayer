//! Echtzeitseitige Ausgabe: liest aus dem Ringpuffer, ohne Allokation und ohne Locks.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use jam_core::AudioSpec;
use jam_dsp::{DspChain, DspDesign, DspSettings};

/// Zwischen Engine-Thread und Ausgabe geteilter Zustand (nur Atomics).
#[derive(Debug)]
pub struct SharedState {
    /// Gesamtzahl verbrauchter Samples (gelesen oder verworfen) seit Start.
    pub(crate) consumed: AtomicU64,
    /// Samples bis zu diesem Zählerstand werden verworfen (Seek/Stopp/Titelwechsel).
    pub(crate) discard_until: AtomicU64,
    pub(crate) paused: AtomicBool,
    volume_bits: AtomicU32,
    /// Anzahl der Ausgabeblöcke mit zu wenig Daten (Diagnose).
    pub(crate) underruns: AtomicU64,
    /// Aktuelle Klangeinstellungen; der Echtzeitpfad greift nur mit `try_lock` zu.
    dsp: Mutex<DspDesign>,
    dsp_version: AtomicU64,
    pause_fade_ms: AtomicU32,
    declick_ms: AtomicU32,
    /// Abgriff für die Visualisierung (U4).
    pub(crate) vis: crate::vis::VisTap,
    /// Ganzzahlformat des Geräts, das DoP unverändert weitergibt (0 = keins, 1 = S32; H5).
    dop_output: std::sync::atomic::AtomicU8,
    /// Samples `dop_from..dop_until` sind DoP: an ihnen ändert die Ausgabe nichts (H5).
    pub(crate) dop_from: AtomicU64,
    pub(crate) dop_until: AtomicU64,
}

impl SharedState {
    pub(crate) fn new(spec: AudioSpec) -> Arc<Self> {
        Arc::new(Self {
            dsp: Mutex::new(DspDesign::new(
                &DspSettings::default(),
                spec.sample_rate as f32,
            )),
            dsp_version: AtomicU64::new(0),
            pause_fade_ms: AtomicU32::new(jam_core::PlaybackSettings::default().pause_fade_ms),
            declick_ms: AtomicU32::new(jam_core::PlaybackSettings::default().declick_ms),
            consumed: AtomicU64::new(0),
            discard_until: AtomicU64::new(0),
            paused: AtomicBool::new(true),
            volume_bits: AtomicU32::new(1.0f32.to_bits()),
            underruns: AtomicU64::new(0),
            vis: Default::default(),
            dop_output: std::sync::atomic::AtomicU8::new(0),
            dop_from: AtomicU64::new(0),
            dop_until: AtomicU64::new(0),
        })
    }

    /// Gerät für DoP (H5).
    pub(crate) fn dop_output(&self) -> Option<crate::dop::DopFormat> {
        match self.dop_output.load(Ordering::Relaxed) {
            1 => Some(crate::dop::DopFormat::S32),
            _ => None,
        }
    }

    pub(crate) fn set_dop_output(&self, f: Option<crate::dop::DopFormat>) {
        let v = match f {
            Some(crate::dop::DopFormat::S32) => 1,
            // S24 im f32-Pfad nicht vorgesehen (Geräte melden I32)
            Some(crate::dop::DopFormat::S24) | None => 0,
        };
        self.dop_output.store(v, Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    pub(crate) fn set_volume(&self, v: f32) {
        self.volume_bits
            .store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn underruns(&self) -> u64 {
        self.underruns.load(Ordering::Relaxed)
    }

    /// Hinterlegt neue Klangeinstellungen (Steuerseite; Filterentwurf läuft hier, nicht im Callback).
    pub(crate) fn set_dsp(&self, design: DspDesign) {
        let mut d = self.dsp.lock().unwrap_or_else(|e| e.into_inner());
        *d = design;
        self.dsp_version.fetch_add(1, Ordering::Release);
    }

    pub(crate) fn set_fades(&self, pause_fade_ms: u32, declick_ms: u32) {
        self.pause_fade_ms.store(pause_fade_ms, Ordering::Relaxed);
        self.declick_ms.store(declick_ms, Ordering::Relaxed);
    }

    pub(crate) fn dsp_settings(&self) -> DspSettings {
        self.dsp.lock().unwrap_or_else(|e| e.into_inner()).settings
    }
}

/// Lese-Ende der Wiedergabekette. Wird vom Gerätecallback oder beim Offline-Rendering benutzt.
pub struct OutputPipe {
    consumer: rtrb::Consumer<f32>,
    shared: Arc<SharedState>,
    spec: AudioSpec,
    chain: DspChain,
    dsp_version: u64,
    /// Hüllkurve für Pause/Fortsetzen (0 = stumm, 1 = voll).
    env: f32,
    /// Restliche Frames der Einblendung nach einem Verwerfen (Seek/Stopp/Weiter).
    fadein_left: usize,
    fadein_len: usize,
    /// Es wurde zuletzt hörbar ausgegeben (dann wird vor dem Verwerfen ausgeblendet).
    sounding: bool,
    /// Zählerstand vor dem letzten `pop` (Lage der Samples im Strom, für DoP)
    last_start: u64,
}

impl OutputPipe {
    pub(crate) fn new(
        consumer: rtrb::Consumer<f32>,
        shared: Arc<SharedState>,
        spec: AudioSpec,
    ) -> Self {
        let mut chain = DspChain::new(spec.sample_rate as f32, usize::from(spec.channels));
        if let Ok(d) = shared.dsp.lock() {
            chain.set_design(&d);
        }
        Self {
            consumer,
            shared,
            spec,
            chain,
            dsp_version: 0,
            env: 0.0,
            fadein_left: 0,
            fadein_len: 0,
            sounding: false,
            last_start: 0,
        }
    }

    pub fn spec(&self) -> AudioSpec {
        self.spec
    }

    fn ms_frames(&self, ms: u32) -> usize {
        (u64::from(ms) * u64::from(self.spec.sample_rate) / 1000) as usize
    }

    /// Übernimmt geänderte Klangeinstellungen, ohne zu blockieren.
    fn sync_dsp(&mut self) {
        let v = self.shared.dsp_version.load(Ordering::Acquire);
        if v != self.dsp_version {
            if let Ok(d) = self.shared.dsp.try_lock() {
                self.chain.set_design(&d);
                self.dsp_version = v;
            }
        }
    }

    /// Verwirft Samples, die nach einem Seek/Stopp nicht mehr hörbar sein sollen.
    fn discard_stale(&mut self) {
        let until = self.shared.discard_until.load(Ordering::Acquire);
        let mut consumed = self.shared.consumed.load(Ordering::Relaxed);
        while consumed < until {
            let n = ((until - consumed) as usize).min(self.consumer.slots());
            if n == 0 {
                break;
            }
            if let Ok(chunk) = self.consumer.read_chunk(n) {
                chunk.commit_all();
            }
            consumed += n as u64;
            self.shared.consumed.store(consumed, Ordering::Release);
        }
    }

    fn pop(&mut self, out: &mut [f32]) -> usize {
        let (filled, _) = self.consumer.pop_partial_slice(out);
        let n = filled.len();
        self.last_start = self.shared.consumed.fetch_add(n as u64, Ordering::Release);
        n
    }

    /// Liest bis zu `out.len()` Samples (ganze Frames), wendet Ein-/Ausblendungen,
    /// Klangbearbeitung und Lautstärke an und gibt die Anzahl gelesener Samples zurück.
    /// Im Pausenzustand wird nach dem Ausblenden nichts mehr gelesen.
    pub fn pull(&mut self, out: &mut [f32]) -> usize {
        self.sync_dsp();
        let ch = usize::from(self.spec.channels);
        let paused = self.shared.paused.load(Ordering::Acquire);
        // DoP (H5): keine Blenden – sie würden die Kennungen zerstören
        let dop = self.in_dop(self.shared.consumed.load(Ordering::Relaxed));
        let pause_frames = if dop {
            0
        } else {
            self.ms_frames(self.shared.pause_fade_ms.load(Ordering::Relaxed))
        };
        if paused && (pause_frames == 0 || self.env <= 0.0) {
            self.env = 0.0;
            return 0;
        }
        let vol = self.shared.volume();

        // Veraltete Daten (Seek/Stopp/Weiter): kurz ausblenden, dann verwerfen.
        let until = self.shared.discard_until.load(Ordering::Acquire);
        let consumed = self.shared.consumed.load(Ordering::Relaxed);
        if consumed < until {
            let declick = self.ms_frames(self.shared.declick_ms.load(Ordering::Relaxed));
            if self.sounding && declick > 0 && self.env > 0.0 && !dop {
                let k = (declick * ch)
                    .min((until - consumed) as usize)
                    .min(self.consumer.slots())
                    .min(out.len())
                    / ch
                    * ch;
                if k > 0 {
                    let n = self.pop(&mut out[..k]);
                    let frames = n / ch;
                    for (i, frame) in out[..n].chunks_exact_mut(ch).enumerate() {
                        let g = self.env * (1.0 - (i + 1) as f32 / frames as f32);
                        frame.iter_mut().for_each(|s| *s *= g);
                    }
                    self.discard_stale();
                    self.sounding = false;
                    self.fadein_len = declick;
                    self.fadein_left = declick;
                    self.process(&mut out[..n], vol);
                    return n;
                }
            }
            self.discard_stale();
            self.sounding = false;
            if self.shared.consumed.load(Ordering::Relaxed) < until {
                return 0;
            }
        }

        let mut want = out.len().min(self.consumer.slots()) / ch * ch;
        if paused {
            // nur noch so viel lesen, wie die Ausblendung dauert
            let remaining = (self.env * pause_frames as f32).ceil() as usize;
            want = want.min(remaining.max(1) * ch);
        }
        if want == 0 {
            return 0;
        }
        let n = self.pop(&mut out[..want]);
        let step = if pause_frames == 0 {
            1.0
        } else {
            1.0 / pause_frames as f32
        };
        if dop {
            self.fadein_left = 0;
        }
        let shaping = paused || self.env < 1.0 || self.fadein_left > 0;
        if shaping {
            for frame in out[..n].chunks_exact_mut(ch) {
                self.env = if paused {
                    (self.env - step).max(0.0)
                } else {
                    (self.env + step).min(1.0)
                };
                let mut g = self.env;
                if self.fadein_left > 0 {
                    g *= 1.0 - self.fadein_left as f32 / self.fadein_len as f32;
                    self.fadein_left -= 1;
                }
                if g != 1.0 {
                    frame.iter_mut().for_each(|s| *s *= g);
                }
            }
        }
        self.sounding = n > 0;
        self.process(&mut out[..n], vol);
        n
    }

    /// Klangbearbeitung, Abgriff der Visualisierung (vor der Lautstärke, Rückfrage 168),
    /// Lautstärke. DoP-Samples (H5) bleiben unberührt: nur die Teile davor und danach.
    fn process(&mut self, buf: &mut [f32], vol: f32) {
        let start = self.last_start;
        let end = start + buf.len() as u64;
        let from = self.shared.dop_from.load(Ordering::Acquire);
        let until = self.shared.dop_until.load(Ordering::Acquire);
        if from >= until || until <= start || from >= end {
            self.process_pcm(buf, vol);
            return;
        }
        let ch = self.spec.channels.max(1) as u64;
        // auf ganze Frames (Grenzen liegen immer auf Frames)
        let a = ((from.max(start) - start) / ch * ch) as usize;
        let b = ((until.min(end) - start) / ch * ch) as usize;
        let (head, rest) = buf.split_at_mut(a);
        let (_dop, tail) = rest.split_at_mut(b - a);
        if !head.is_empty() {
            self.process_pcm(head, vol);
        }
        if !tail.is_empty() {
            self.process_pcm(tail, vol);
        }
    }

    /// Liegt Sample `at` im DoP-Bereich?
    fn in_dop(&self, at: u64) -> bool {
        let from = self.shared.dop_from.load(Ordering::Acquire);
        let until = self.shared.dop_until.load(Ordering::Acquire);
        (from..until).contains(&at)
    }

    fn process_pcm(&mut self, buf: &mut [f32], vol: f32) {
        let ch = usize::from(self.spec.channels);
        self.chain.process_effects(buf);
        self.shared.vis.write(buf, ch);
        self.chain.process_volume(buf, ch, vol);
    }

    /// Füllt `out` vollständig (fehlende Daten als Stille). Für den Gerätecallback.
    pub fn render(&mut self, out: &mut [f32]) {
        let n = self.pull(out);
        if n < out.len() {
            if !self.shared.paused.load(Ordering::Relaxed) && n > 0 {
                self.shared.underruns.fetch_add(1, Ordering::Relaxed);
            }
            out[n..].fill(0.0);
        }
    }
}
