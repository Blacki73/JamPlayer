//! `f32` → ganzzahliges PCM mit wahlweisem Dither (F5).
//!
//! Ohne Dither wird gerundet: eine Quelle mit derselben oder geringerer Bit-Tiefe kommt
//! bitgenau zurück. Mit Dither kommt vor dem Runden dreieckverteiltes Rauschen (TPDF) von
//! ±1 LSB dazu; das verteilt den Rundungsfehler als gleichmäßiges Rauschen statt als
//! signalabhängige Verzerrung. Der Zufallsgenerator ist fest geimpft (gleiche Ausgabe bei
//! gleicher Eingabe).

/// Wandelt Blöcke von `f32` (−1…1) in vorzeichenbehaftete Ganzzahlen mit `bits` (16/24).
#[derive(Debug, Clone)]
pub struct Quantizer {
    scale: f64,
    min: f64,
    max: f64,
    dither: bool,
    state: u64,
}

impl Quantizer {
    /// `dither`: TPDF-Dither vor dem Runden.
    pub fn new(bits: u8, dither: bool) -> Quantizer {
        let scale = f64::from(1u32 << (bits.clamp(8, 24) - 1));
        Quantizer {
            scale,
            min: -scale,
            max: scale - 1.0,
            dither,
            state: 0x9E37_79B9_7F4A_7C15,
        }
    }

    /// Gleichverteilt in [0, 1) (xorshift64*).
    fn uniform(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// `samples` umwandeln und an `out` anhängen.
    pub fn run(&mut self, samples: &[f32], out: &mut Vec<i32>) {
        out.reserve(samples.len());
        for &x in samples {
            let mut v = f64::from(x) * self.scale;
            if self.dither {
                v += self.uniform() - self.uniform();
            }
            out.push(v.round().clamp(self.min, self.max) as i32);
        }
    }
}

/// Braucht die Wandlung von einer Quelle mit `source_bits` (soweit bekannt) nach `bits`
/// Dither? Nur wenn die Quelle feiner aufgelöst ist oder ihre Auflösung unbekannt ist
/// (verlustbehaftet, Gleitkomma, Synthese).
pub fn needs_dither(source_bits: Option<u32>, bits: u8) -> bool {
    source_bits.is_none_or(|b| b > u32::from(bits))
}

/// Ganzzahlen mit `bits` (16/24) als Little Endian an `out` anhängen.
pub fn to_le(samples: &[i32], bits: u8, out: &mut Vec<u8>) {
    if bits == 24 {
        for &v in samples {
            out.extend_from_slice(&v.to_le_bytes()[..3]);
        }
    } else {
        for &v in samples {
            out.extend_from_slice(&(v as i16).to_le_bytes());
        }
    }
}

/// Ganzzahlen mit `bits` (16/24) als Big Endian an `out` anhängen (AIFF).
pub fn to_be(samples: &[i32], bits: u8, out: &mut Vec<u8>) {
    if bits == 24 {
        for &v in samples {
            out.extend_from_slice(&v.to_be_bytes()[1..]);
        }
    } else {
        for &v in samples {
            out.extend_from_slice(&(v as i16).to_be_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_without_dither() {
        let mut q = Quantizer::new(16, false);
        let src: Vec<f32> = [-32768i32, -1, 0, 1, 12345, 32767]
            .iter()
            .map(|v| *v as f32 / 32768.0)
            .collect();
        let mut out = Vec::new();
        q.run(&src, &mut out);
        assert_eq!(out, [-32768, -1, 0, 1, 12345, 32767]);
        let mut q = Quantizer::new(24, false);
        out.clear();
        q.run(&[-1.0, 2.0, 1.0 / 8_388_608.0], &mut out);
        assert_eq!(out, [-8_388_608, 8_388_607, 1]);
        let mut b = Vec::new();
        to_le(&out, 24, &mut b);
        assert_eq!(b[..3], [0, 0, 0x80]);
        b.clear();
        to_be(&[1, -2], 16, &mut b);
        assert_eq!(b, [0, 1, 0xFF, 0xFE]);
    }

    #[test]
    fn dither_is_small_and_unbiased() {
        let mut q = Quantizer::new(16, true);
        let x = 0.3 / 32768.0;
        let mut out = Vec::new();
        q.run(&vec![x as f32; 20000], &mut out);
        assert!(out.iter().all(|v| (-1..=2).contains(v)));
        let mean = out.iter().map(|v| f64::from(*v)).sum::<f64>() / out.len() as f64;
        assert!((mean - 0.3).abs() < 0.05, "Mittel {mean}");
        assert!(needs_dither(None, 16));
        assert!(needs_dither(Some(24), 16));
        assert!(!needs_dither(Some(16), 16));
        assert!(!needs_dither(Some(16), 24));
    }
}
