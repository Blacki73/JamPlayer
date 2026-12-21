//! Abgriff der Ausgabe für die Visualisierung (`skin-visual.md`, U4).
//!
//! Der Ausgabepfad schreibt nach der Klangbearbeitung und **vor** der Lautstärke (Festlegung
//! U4, Rückfrage 168) die letzten Frames als Stereopaare in einen Ringpuffer. Der Echtzeitpfad
//! greift nur mit `try_lock` zu und verwirft den Block, wenn die Oberfläche gerade liest.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Länge des Ringpuffers in Frames (reicht für eine FFT mit 2048 Punkten bei 25 Bildern/s).
pub const TAP_FRAMES: usize = 4096;

#[derive(Debug)]
struct Ring {
    data: Vec<[f32; 2]>,
    /// Nächste Schreibstelle.
    pos: usize,
}

/// Letzte Ausgabeframes (links, rechts) für Spektrum- und Wellenformanzeigen.
#[derive(Debug)]
pub struct VisTap {
    ring: Mutex<Ring>,
    /// Anzahl geschriebener Frames seit Start (steht still bei Pause, Stopp und Leerlauf).
    written: AtomicU64,
}

impl Default for VisTap {
    fn default() -> Self {
        Self {
            ring: Mutex::new(Ring {
                data: vec![[0.0; 2]; TAP_FRAMES],
                pos: 0,
            }),
            written: AtomicU64::new(0),
        }
    }
}

impl VisTap {
    /// Schreibt verschachtelte Samples mit `channels` Kanälen (Echtzeitpfad, ohne Allokation).
    /// Mono gilt für beide Seiten; bei mehr als zwei Kanälen zählen die ersten beiden
    /// (vorne links/rechts in beiden Kanalreihenfolgen).
    pub(crate) fn write(&self, buf: &[f32], channels: usize) {
        if channels == 0 || buf.len() < channels {
            return;
        }
        let Ok(mut r) = self.ring.try_lock() else {
            return;
        };
        let frames = buf.len() / channels;
        // nur die letzten TAP_FRAMES Frames sind von Belang
        let skip = frames.saturating_sub(TAP_FRAMES);
        for f in buf.chunks_exact(channels).skip(skip) {
            let pair = if channels == 1 {
                [f[0], f[0]]
            } else {
                [f[0], f[1]]
            };
            let p = r.pos;
            r.data[p] = pair;
            r.pos = (p + 1) % TAP_FRAMES;
        }
        drop(r);
        self.written.fetch_add(frames as u64, Ordering::Release);
    }

    /// Anzahl bisher geschriebener Frames.
    pub fn written(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    /// Kopiert die letzten `n` Frames (älteste zuerst, höchstens [`TAP_FRAMES`]) nach `out`
    /// und liefert den Zählerstand [`VisTap::written`] dazu.
    pub fn latest(&self, n: usize, out: &mut Vec<[f32; 2]>) -> u64 {
        let n = n.min(TAP_FRAMES);
        out.clear();
        let r = self.ring.lock().unwrap_or_else(|e| e.into_inner());
        let start = (r.pos + TAP_FRAMES - n) % TAP_FRAMES;
        out.extend((0..n).map(|k| r.data[(start + k) % TAP_FRAMES]));
        self.written()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_latest_frames_in_order() {
        let t = VisTap::default();
        let buf: Vec<f32> = (0..10).map(|k| k as f32).collect();
        t.write(&buf, 2);
        let mut out = Vec::new();
        assert_eq!(t.latest(3, &mut out), 5);
        assert_eq!(out, vec![[4.0, 5.0], [6.0, 7.0], [8.0, 9.0]]);
        // Mono auf beide Seiten
        t.write(&[0.5], 1);
        t.latest(1, &mut out);
        assert_eq!(out, vec![[0.5, 0.5]]);
        // mehr als der Ring fasst: die letzten bleiben
        let big: Vec<f32> = (0..TAP_FRAMES + 7).map(|k| k as f32).collect();
        t.write(&big, 1);
        t.latest(1, &mut out);
        assert_eq!(out[0][0], (TAP_FRAMES + 6) as f32);
        assert_eq!(t.written(), 5 + 1 + (TAP_FRAMES + 7) as u64);
    }
}
