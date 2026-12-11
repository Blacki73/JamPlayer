//! Beschreibung eines PCM-Datenstroms.

use std::fmt;
use std::time::Duration;

/// Abtastrate und Kanalzahl eines Datenstroms aus verschachtelten (interleaved) `f32`-Samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioSpec {
    /// Abtastrate in Hz.
    pub sample_rate: u32,
    /// Anzahl der Kanäle.
    pub channels: u16,
}

impl AudioSpec {
    pub const fn new(sample_rate: u32, channels: u16) -> Self {
        Self {
            sample_rate,
            channels,
        }
    }

    /// Anzahl der Frames für die Anzahl Samples (verschachtelt).
    pub fn frames_of(&self, samples: u64) -> u64 {
        samples / u64::from(self.channels.max(1))
    }

    /// Spieldauer für die Anzahl Frames.
    pub fn duration_of_frames(&self, frames: u64) -> Duration {
        if self.sample_rate == 0 {
            return Duration::ZERO;
        }
        let rate = u64::from(self.sample_rate);
        Duration::from_secs(frames / rate)
            + Duration::from_nanos((frames % rate) * 1_000_000_000 / rate)
    }

    /// Anzahl der Frames (abgerundet) für die Spieldauer.
    /// Frame, das einer Zeit am nächsten liegt (für Abschnittsgrenzen: CUE-Zeiten werden so
    /// exakt getroffen, obwohl `Duration` Nanosekunden abschneidet).
    pub fn nearest_frame(&self, d: Duration) -> u64 {
        ((d.as_nanos() * u128::from(self.sample_rate) + 500_000_000) / 1_000_000_000) as u64
    }

    pub fn frames_of_duration(&self, d: Duration) -> u64 {
        (d.as_nanos() * u128::from(self.sample_rate) / 1_000_000_000) as u64
    }
}

impl fmt::Display for AudioSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz, {} Kanäle", self.sample_rate, self.channels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_time_roundtrip() {
        let s = AudioSpec::new(44_100, 2);
        assert_eq!(s.frames_of(88_200), 44_100);
        assert_eq!(s.duration_of_frames(44_100), Duration::from_secs(1));
        assert_eq!(s.duration_of_frames(22_050), Duration::from_millis(500));
        assert_eq!(s.frames_of_duration(Duration::from_millis(1500)), 66_150);
    }
}
