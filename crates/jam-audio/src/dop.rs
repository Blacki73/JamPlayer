//! DSD über PCM („DoP“, H5, Rückfrage 447): DSD-Bits unverändert in PCM-Samples verpackt, für
//! Wandler, die DSD so annehmen.
//!
//! **Packung** (offene DoP-Beschreibung 1.1): je Kanal und PCM-Frame ein 24-Bit-Wort aus einer
//! Kennung im obersten Byte und 16 DSD-Bits darunter – das ältere Byte oben, in jedem Byte das
//! älteste Bit als höchstes. Die Kennung wechselt von Frame zu Frame zwischen `0x05` und `0xFA`
//! (alle Kanäle eines Frames gleich). Die PCM-Rate ist ein Sechzehntel der DSD-Rate
//! (DSD64 → 176,4 kHz). Hier entscheidet die **absolute** Framenummer über die Kennung
//! (gerade = `0x05`): nach dem Spulen geht der Wechsel lückenlos weiter, wenn die Ausgabe
//! weiterläuft.
//!
//! **Ausgabe** als 32-Bit-Ganzzahl, das Wort linksbündig (`S32`, unterstes Byte 0) oder als
//! 24-Bit-Wert (`S24`). Jede Bearbeitung (Lautstärke, Klang, Überblendung, Resampling)
//! zerstört das Signal; [`check`] prüft die Bedingungen, eine [`DopSink`] nimmt die Wörter
//! unverändert an.

use crate::dsd::Dsd;
use crate::error::Result;

/// Kennung gerader Frames.
pub const MARKER_EVEN: u8 = 0x05;
/// Kennung ungerader Frames.
pub const MARKER_ODD: u8 = 0xFA;
/// Frames je [`DopReader::next`].
const CHUNK: u64 = 4096;

/// PCM-Rate für DoP zur DSD-Rate `dsd_rate`.
pub fn pcm_rate(dsd_rate: u32) -> u32 {
    dsd_rate / 16
}

/// Kennung von Frame `frame`.
pub fn marker(frame: u64) -> u8 {
    if frame.is_multiple_of(2) {
        MARKER_EVEN
    } else {
        MARKER_ODD
    }
}

/// 24-Bit-Wort aus Kennung und zwei DSD-Bytes (älteres zuerst).
pub fn word(marker: u8, older: u8, newer: u8) -> u32 {
    u32::from(marker) << 16 | u32::from(older) << 8 | u32::from(newer)
}

/// Sampleformat der Ausgabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DopFormat {
    /// 32 Bit, Wort in den oberen 24 Bit
    S32,
    /// 24 Bit (vorzeichenbehaftet, rechtsbündig in `i32`)
    S24,
}

impl DopFormat {
    /// Wort → Sample.
    pub fn sample(self, w: u32) -> i32 {
        match self {
            DopFormat::S32 => (w << 8) as i32,
            // Vorzeichen aus Bit 23
            DopFormat::S24 => ((w << 8) as i32) >> 8,
        }
    }
}

/// Liest eine DSD-Datei als DoP-Frames.
pub struct DopReader {
    dsd: Dsd,
    /// nächstes Frame
    pos: u64,
    /// Frames gesamt
    pub frames: u64,
    pub format: DopFormat,
}

impl DopReader {
    pub fn new(dsd: Dsd, format: DopFormat) -> DopReader {
        DopReader {
            frames: dsd.bytes_per_channel().div_ceil(2),
            dsd,
            pos: 0,
            format,
        }
    }

    /// PCM-Rate.
    pub fn rate(&self) -> u32 {
        pcm_rate(self.dsd.dsd_rate())
    }

    pub fn channels(&self) -> u16 {
        self.dsd.channels()
    }

    /// Hängt bis zu 4096 Frames (verschachtelt) an `out` an; `Ok(false)` am Ende.
    pub fn next(&mut self, out: &mut Vec<i32>) -> Result<bool> {
        if self.pos >= self.frames {
            return Ok(false);
        }
        let n = CHUNK.min(self.frames - self.pos);
        let ch = usize::from(self.dsd.channels());
        let first = self.pos;
        let format = self.format;
        let bytes = self.dsd.raw(2 * first, 2 * n as usize)?;
        out.reserve(n as usize * ch);
        for k in 0..n as usize {
            let m = marker(first + k as u64);
            for b in bytes.iter().take(ch) {
                out.push(format.sample(word(m, b[2 * k], b[2 * k + 1])));
            }
        }
        self.pos += n;
        Ok(true)
    }

    /// Springt zu Frame `frame` (höchstens ans Ende).
    pub fn seek(&mut self, frame: u64) -> u64 {
        self.pos = frame.min(self.frames);
        self.pos
    }
}

/// Was das Ausgabegerät kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceCaps {
    /// Rate, Kanäle und Ganzzahlformat mit mindestens 24 Bit möglich
    pub rate_ok: bool,
    pub format: Option<DopFormat>,
}

/// Lage der Wiedergabe, wenn ein DSD-Titel beginnt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conditions {
    /// Einstellung „DSD als DoP ausgeben“
    pub enabled: bool,
    /// Lautstärke (Regler) – nur 1,0 lässt die Wörter unverändert
    pub volume: f32,
    /// Klangbearbeitung aus (Equalizer, Effekte, Balance Mitte)
    pub dsp_off: bool,
    /// Überblendung, Pausenblende, Entklicken, ReplayGain, Tempo: alles aus
    pub mixing_off: bool,
    pub device: DeviceCaps,
}

/// Warum PCM statt DoP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Disabled,
    Volume,
    Dsp,
    Mixing,
    Device,
}

/// DoP möglich? Sonst der erste Grund (dann wird wie bisher nach PCM gewandelt).
pub fn check(c: &Conditions) -> std::result::Result<DopFormat, Refusal> {
    if !c.enabled {
        return Err(Refusal::Disabled);
    }
    if c.volume != 1.0 {
        return Err(Refusal::Volume);
    }
    if !c.dsp_off {
        return Err(Refusal::Dsp);
    }
    if !c.mixing_off {
        return Err(Refusal::Mixing);
    }
    match c.device {
        DeviceCaps {
            rate_ok: true,
            format: Some(f),
        } => Ok(f),
        _ => Err(Refusal::Device),
    }
}

/// Klangbearbeitung wirkungslos (für [`Conditions::dsp_off`]): kein Effekt eingeschaltet,
/// Equalizer ohne Wirkung, Balance in der Mitte. Der Begrenzer zählt nicht (DoP läuft an ihm
/// vorbei).
pub fn dsp_off(s: &jam_dsp::DspSettings) -> bool {
    !s.eq.is_active()
        && !s.bass.enabled
        && !s.enhancer.enabled
        && !s.voice_remover.enabled
        && !s.chorus.enabled
        && !s.flanger.enabled
        && !s.echo.enabled
        && !s.reverb.enabled
        && s.balance == 0.0
}

/// Wiedergabe-Einstellungen ohne Mischen und Pegeländerung (für [`Conditions::mixing_off`]).
pub fn mixing_off(p: &jam_core::PlaybackSettings) -> bool {
    p.crossfade_ms == 0
        && p.pause_fade_ms == 0
        && p.declick_ms == 0
        && p.replay_gain.mode == jam_core::ReplayGainMode::Off
        && !p.silence.enabled
        && jam_dsp::stretch::TempoPitch::is_neutral(p.tempo, p.pitch_semitones, p.speed)
}

/// Nimmt DoP-Samples unverändert an (Gerät oder Attrappe im Test).
pub trait DopSink {
    /// Kann Rate, Kanäle und Format?
    fn caps(&self, rate: u32, channels: u16) -> DeviceCaps;
    /// Verschachtelte Samples.
    fn write(&mut self, samples: &[i32]) -> Result<()>;
}

/// Spielt `reader` vollständig in `sink`; liefert die Anzahl Frames.
pub fn play(reader: &mut DopReader, sink: &mut dyn DopSink) -> Result<u64> {
    let mut buf = Vec::new();
    let mut frames = 0;
    let ch = u64::from(reader.channels().max(1));
    loop {
        buf.clear();
        if !reader.next(&mut buf)? {
            return Ok(frames);
        }
        frames += buf.len() as u64 / ch;
        sink.write(&buf)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_layout() {
        assert_eq!(word(0x05, 0x12, 0x34), 0x05_1234);
        assert_eq!(DopFormat::S32.sample(0x05_1234), 0x0512_3400);
        assert_eq!(DopFormat::S32.sample(0xFA_0000) as u32, 0xFA00_0000);
        assert_eq!(DopFormat::S24.sample(0x05_1234), 0x05_1234);
        assert_eq!(DopFormat::S24.sample(0xFA_FFFF), -0x05_0001);
        assert_eq!((marker(0), marker(1), marker(7)), (0x05, 0xFA, 0xFA));
        assert_eq!(pcm_rate(2_822_400), 176_400);
    }

    #[test]
    fn conditions() {
        let ok = Conditions {
            enabled: true,
            volume: 1.0,
            dsp_off: true,
            mixing_off: true,
            device: DeviceCaps {
                rate_ok: true,
                format: Some(DopFormat::S32),
            },
        };
        assert_eq!(check(&ok), Ok(DopFormat::S32));
        let no = |c: Conditions| check(&c).unwrap_err();
        assert_eq!(
            no(Conditions {
                enabled: false,
                ..ok
            }),
            Refusal::Disabled
        );
        assert_eq!(no(Conditions { volume: 0.99, ..ok }), Refusal::Volume);
        assert_eq!(
            no(Conditions {
                dsp_off: false,
                ..ok
            }),
            Refusal::Dsp
        );
        assert_eq!(
            no(Conditions {
                mixing_off: false,
                ..ok
            }),
            Refusal::Mixing
        );
        let dev = DeviceCaps {
            rate_ok: false,
            format: Some(DopFormat::S32),
        };
        assert_eq!(no(Conditions { device: dev, ..ok }), Refusal::Device);
        let dev = DeviceCaps {
            rate_ok: true,
            format: None,
        };
        assert_eq!(no(Conditions { device: dev, ..ok }), Refusal::Device);
        assert!(dsp_off(&jam_dsp::DspSettings::default()));
        let s = jam_dsp::DspSettings {
            balance: 0.1,
            ..Default::default()
        };
        assert!(!dsp_off(&s));
        assert!(!mixing_off(&jam_core::PlaybackSettings::default()));
        assert!(mixing_off(&jam_core::PlaybackSettings::EXACT));
    }
}
