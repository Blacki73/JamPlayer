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
}

impl SharedState {
    pub(crate) fn new(spec: AudioSpec) -> Arc<Self> {
        Arc::new(Self {
            dsp: Mutex::new(DspDesign::new(
                &DspSettings::default(),
                spec.sample_rate as f32,
            )),
            dsp_version: AtomicU64::new(0),
            consumed: AtomicU64::new(0),
            discard_until: AtomicU64::new(0),
            paused: AtomicBool::new(true),
            volume_bits: AtomicU32::new(1.0f32.to_bits()),
            underruns: AtomicU64::new(0),
        })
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
        }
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

    pub fn spec(&self) -> AudioSpec {
        self.spec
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

    /// Liest bis zu `out.len()` Samples (ganze Frames), wendet Klangbearbeitung und Lautstärke
    /// an und gibt die Anzahl gelesener Samples zurück. Im Pausenzustand wird nichts gelesen.
    pub fn pull(&mut self, out: &mut [f32]) -> usize {
        if self.shared.paused.load(Ordering::Acquire) {
            return 0;
        }
        self.discard_stale();
        let until = self.shared.discard_until.load(Ordering::Acquire);
        if self.shared.consumed.load(Ordering::Relaxed) < until {
            // Zu verwerfende Daten noch nicht vollständig geschrieben.
            return 0;
        }
        let ch = usize::from(self.spec.channels);
        let want = out.len().min(self.consumer.slots()) / ch * ch;
        if want == 0 {
            return 0;
        }
        let (filled, _) = self.consumer.pop_partial_slice(&mut out[..want]);
        let n = filled.len();
        self.sync_dsp();
        let vol = self.shared.volume();
        self.chain.process(&mut out[..n], ch, vol);
        self.shared.consumed.fetch_add(n as u64, Ordering::Release);
        n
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
