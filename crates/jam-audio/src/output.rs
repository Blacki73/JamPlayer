//! Geräteausgabe über cpal (ALSA; unter PipeWire/PulseAudio über deren ALSA-Plugins).

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use jam_core::AudioSpec;

use crate::error::{AudioError, Result};
use crate::pipe::OutputPipe;

/// Ein Ausgabegerät mit gewähltem Format; nach [`DeviceOutput::start`] läuft der Datenstrom.
pub struct DeviceOutput {
    device: cpal::Device,
    config: StreamConfig,
    format: SampleFormat,
    stream: Option<cpal::Stream>,
}

pub use crate::devices::{DeviceEntry, DeviceKind};

fn out_err(e: impl std::fmt::Display) -> AudioError {
    AudioError::Output(e.to_string())
}

std::thread_local! {
    /// Abgefangene Meldungen der ALSA-Bibliothek (BUG-015).
    static ALSA_MESSAGES: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Führt `f` aus und fängt dabei die Meldungen der ALSA-Bibliothek ab, die sie sonst selbst
/// auf stderr schreibt (z. B. acht Zeilen `ALSA lib …` ohne Soundkarte, BUG-015). Benutzt den
/// thread-lokalen Fehler-Handler der `alsa`-Bindung (sicheres API, kein eigenes `unsafe`); er
/// bleibt für diesen Thread installiert. Die Meldungen liefert [`take_alsa_messages`].
#[cfg(target_os = "linux")]
fn quiet_alsa<T>(f: impl FnOnce() -> T) -> T {
    let out = alsa::Output::local_error_handler().ok();
    let r = f();
    if let Some(o) = out {
        let text = o.borrow().to_string();
        if !text.is_empty() {
            ALSA_MESSAGES.with_borrow_mut(|m| m.push_str(&text));
        }
    }
    r
}

#[cfg(not(target_os = "linux"))]
fn quiet_alsa<T>(f: impl FnOnce() -> T) -> T {
    f()
}

/// Abgefangene Meldungen der ALSA-Bibliothek dieses Threads seit dem letzten Aufruf
/// (Diagnose, z. B. mit `JAMPLAYER_DEBUG`).
pub fn take_alsa_messages() -> String {
    ALSA_MESSAGES.with_borrow_mut(std::mem::take)
}

/// Listet die Ausgabegeräte des Standard-Hosts (ALSA), geordnet nach Art (S13, siehe
/// [`crate::devices`]); die kurze Liste liefert [`crate::devices::short_list`].
pub fn list_devices() -> Result<Vec<DeviceEntry>> {
    quiet_alsa(list_devices_inner)
}

fn list_devices_inner() -> Result<Vec<DeviceEntry>> {
    let host = cpal::default_host();
    let default_id = host
        .default_output_device()
        .and_then(|d| d.id().ok())
        .map(|id| id.to_string());
    let mut raw = Vec::new();
    for d in host.output_devices().map_err(out_err)? {
        let Ok(id) = d.id() else { continue };
        let desc = d.description().ok().map(|desc| {
            let lines: Vec<&str> = desc.extended().collect();
            if lines.is_empty() {
                desc.name().to_owned()
            } else {
                lines.join("\n")
            }
        });
        raw.push(crate::devices::RawDevice {
            id: id.to_string(),
            desc,
        });
    }
    Ok(crate::devices::classify(&raw, default_id.as_deref()))
}

impl DeviceOutput {
    /// Öffnet das Gerät `id` (siehe [`list_devices`]) oder das Standardgerät.
    pub fn open(id: Option<&str>) -> Result<Self> {
        quiet_alsa(|| Self::open_inner(id))
    }

    fn open_inner(id: Option<&str>) -> Result<Self> {
        let host = cpal::default_host();
        let device = match id {
            Some(id) => {
                let parsed = id.parse().map_err(out_err)?;
                host.device_by_id(&parsed)
            }
            None => host.default_output_device(),
        }
        .ok_or_else(|| AudioError::Output("kein Ausgabegerät gefunden".into()))?;
        let default = device.default_output_config().map_err(out_err)?;
        Ok(Self {
            format: default.sample_format(),
            config: default.into(),
            device,
            stream: None,
        })
    }

    /// Ganzzahlformat für DoP (H5): nur 32 Bit Ganzzahl gibt die Wörter unverändert weiter.
    pub fn dop_format(&self) -> Option<crate::dop::DopFormat> {
        (self.format == SampleFormat::I32).then_some(crate::dop::DopFormat::S32)
    }

    /// Format, in dem das Gerät Daten erwartet.
    pub fn spec(&self) -> AudioSpec {
        AudioSpec::new(self.config.sample_rate, self.config.channels)
    }

    pub fn start(&mut self, pipe: OutputPipe) -> Result<()> {
        quiet_alsa(|| self.start_inner(pipe))
    }

    fn start_inner(&mut self, pipe: OutputPipe) -> Result<()> {
        let stream = match self.format {
            SampleFormat::F32 => self.build::<f32>(pipe),
            SampleFormat::F64 => self.build::<f64>(pipe),
            SampleFormat::I16 => self.build::<i16>(pipe),
            SampleFormat::I32 => self.build::<i32>(pipe),
            SampleFormat::U16 => self.build::<u16>(pipe),
            SampleFormat::U8 => self.build::<u8>(pipe),
            SampleFormat::I8 => self.build::<i8>(pipe),
            other => Err(AudioError::Output(format!(
                "Sampleformat {other} nicht unterstützt"
            ))),
        }?;
        stream.play().map_err(out_err)?;
        self.stream = Some(stream);
        Ok(())
    }

    fn build<T>(&self, mut pipe: OutputPipe) -> Result<cpal::Stream>
    where
        T: SizedSample + FromSample<f32>,
    {
        // Vorab reserviert; wächst nur, falls das Gerät größere Blöcke anfordert.
        let mut scratch = vec![0.0f32; 16_384];
        self.device
            .build_output_stream(
                self.config,
                move |data: &mut [T], _| {
                    if scratch.len() < data.len() {
                        scratch.resize(data.len(), 0.0);
                    }
                    let buf = &mut scratch[..data.len()];
                    pipe.render(buf);
                    for (d, s) in data.iter_mut().zip(buf.iter()) {
                        *d = T::from_sample(*s);
                    }
                },
                |e| eprintln!("Audioausgabe: {e}"),
                None,
            )
            .map_err(out_err)
    }
}
