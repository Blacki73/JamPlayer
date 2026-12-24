//! MIDI (.mid/.midi/.kar/.rmi, F4, Rückfrage 395): eigener Sequenzer über den Ereignissen aus
//! `jam_tags::midi`, Klangerzeugung mit `rustysynth` und der SoundFont aus den Einstellungen.
//!
//! Ereignisse wirken an ihrem Frame (der Block wird dort geteilt). Spulen: Synthesizer
//! zurücksetzen und alle Nachrichten vor dem Ziel außer Noten nachspielen (Programme, Regler,
//! Tonhöhenrad); Noten, die über das Ziel hinaus klingen würden, fehlen danach. Ende = Ende
//! der längsten Spur.

use std::path::Path;
use std::sync::Arc;

use jam_tags::midi::{Event, Smf};
use rustysynth::{Synthesizer, SynthesizerSettings};

use crate::error::{AudioError, Result};

/// Ausgaberate.
pub const RATE: u32 = 44_100;
/// Frames je Block.
const CHUNK: usize = 1024;

/// Meldung ohne SoundFont.
pub const NO_SOUNDFONT: &str =
    "MIDI braucht eine SoundFont (SF2) – in den Einstellungen unter „Wiedergabe“ wählen oder \
     das Paket fluid-soundfont-gm installieren";

/// Geöffnete MIDI-Datei.
pub struct Midi {
    synth: Synthesizer,
    events: Arc<Vec<Event>>,
    /// Nächstes Ereignis.
    next: usize,
    pos: u64,
    pub frames: u64,
    pub smf_title: Option<String>,
    left: Vec<f32>,
    right: Vec<f32>,
}

fn frame_of(e: &Event) -> u64 {
    (e.time * f64::from(RATE)).round().max(0.0) as u64
}

impl Midi {
    pub fn open(path: &Path) -> Result<Midi> {
        let smf = jam_tags::midi::read(path).map_err(AudioError::Decode)?;
        let sf_path = crate::formats::effective_soundfont()
            .ok_or_else(|| AudioError::Unsupported(NO_SOUNDFONT.into()))?;
        let sf = crate::formats::soundfont(&sf_path)?;
        Self::with_soundfont(smf, &sf)
    }

    pub(crate) fn with_soundfont(smf: Smf, sf: &Arc<rustysynth::SoundFont>) -> Result<Midi> {
        let settings = SynthesizerSettings::new(RATE as i32);
        let synth = Synthesizer::new(sf, &settings)
            .map_err(|e| AudioError::Decode(format!("Synthesizer: {e:?}")))?;
        let frames = (smf.duration.as_secs_f64() * f64::from(RATE)).round() as u64;
        Ok(Midi {
            synth,
            events: Arc::new(smf.events),
            next: 0,
            pos: 0,
            frames,
            smf_title: smf.title,
            left: vec![0.0; CHUNK],
            right: vec![0.0; CHUNK],
        })
    }

    fn send(&mut self, e: Event) {
        self.synth.process_midi_message(
            i32::from(e.channel()),
            i32::from(e.command()),
            i32::from(e.data1),
            i32::from(e.data2),
        );
    }

    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.pos >= self.frames {
            return Ok(false);
        }
        let end = (self.pos + CHUNK as u64).min(self.frames);
        while self.pos < end {
            // fällige Ereignisse
            while let Some(&e) = self.events.get(self.next) {
                if frame_of(&e) > self.pos {
                    break;
                }
                self.send(e);
                self.next += 1;
            }
            let until = self
                .events
                .get(self.next)
                .map_or(end, |e| frame_of(e).min(end))
                .max(self.pos + 1);
            let n = (until - self.pos) as usize;
            self.synth.render(&mut self.left[..n], &mut self.right[..n]);
            for k in 0..n {
                out.push(self.left[k]);
                out.push(self.right[k]);
            }
            self.pos = until;
        }
        Ok(true)
    }

    /// Springt zu `frame`: Synthesizer zurücksetzen, Zustand ohne Noten nachspielen.
    pub fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        let frame = frame.min(self.frames);
        self.synth.reset();
        let events = self.events.clone();
        let mut next = 0;
        for e in events.iter() {
            if frame_of(e) >= frame {
                break;
            }
            if !matches!(e.command(), 0x80 | 0x90 | 0xa0) {
                self.send(*e);
            }
            next += 1;
        }
        self.next = next;
        self.pos = frame;
        Ok(frame)
    }
}
