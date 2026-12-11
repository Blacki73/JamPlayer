//! Lautsprecherpositionen und Kanalbelegungen.

/// Lautsprecherposition eines Kanals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Speaker {
    FrontLeft,
    FrontRight,
    FrontCenter,
    Lfe,
    /// Hinten links (bei 5.1 oft „Surround links“).
    BackLeft,
    BackRight,
    FrontLeftCenter,
    FrontRightCenter,
    BackCenter,
    SideLeft,
    SideRight,
    /// Sonstige (Höhen-, Bodenkanäle …); Wert = Index im Bitfeld der Quelle.
    Other(u8),
}

use Speaker::*;

/// Kanalreihenfolge der Ausgabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputOrder {
    /// WAVE/FLAC-Reihenfolge (FL FR FC LFE BL BR SL SR) – Dateien, Offline-Rendering.
    #[default]
    Wave,
    /// ALSA-Standardreihenfolge (FL FR RL RR FC LFE SL SR) – Geräteausgabe.
    Alsa,
}

/// Übliche Belegung für eine Kanalzahl ohne Positionsangaben (WAVE-Reihenfolge).
pub fn default_layout(channels: u16) -> Vec<Speaker> {
    match channels {
        1 => vec![FrontCenter],
        2 => vec![FrontLeft, FrontRight],
        3 => vec![FrontLeft, FrontRight, FrontCenter],
        4 => vec![FrontLeft, FrontRight, BackLeft, BackRight],
        5 => vec![FrontLeft, FrontRight, FrontCenter, BackLeft, BackRight],
        6 => vec![FrontLeft, FrontRight, FrontCenter, Lfe, BackLeft, BackRight],
        7 => vec![
            FrontLeft,
            FrontRight,
            FrontCenter,
            Lfe,
            BackCenter,
            SideLeft,
            SideRight,
        ],
        8 => vec![
            FrontLeft,
            FrontRight,
            FrontCenter,
            Lfe,
            BackLeft,
            BackRight,
            SideLeft,
            SideRight,
        ],
        n => (0..n).map(|i| Other(i as u8)).collect(),
    }
}

/// Belegung eines Ausgabegeräts bzw. einer Ausgabedatei.
pub fn output_layout(channels: u16, order: OutputOrder) -> Vec<Speaker> {
    match (order, channels) {
        (OutputOrder::Alsa, 1) => vec![FrontCenter],
        (OutputOrder::Alsa, 4) => vec![FrontLeft, FrontRight, BackLeft, BackRight],
        (OutputOrder::Alsa, 5) => vec![FrontLeft, FrontRight, BackLeft, BackRight, FrontCenter],
        (OutputOrder::Alsa, 6) => {
            vec![FrontLeft, FrontRight, BackLeft, BackRight, FrontCenter, Lfe]
        }
        (OutputOrder::Alsa, 8) => vec![
            FrontLeft,
            FrontRight,
            BackLeft,
            BackRight,
            FrontCenter,
            Lfe,
            SideLeft,
            SideRight,
        ],
        _ => default_layout(channels),
    }
}

/// Wie Kanäle zusammengeführt werden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ChannelMode {
    /// Automatisch nach Lautsprecherpositionen.
    #[default]
    Auto,
    /// Alles zu Mono zusammenmischen (auf den vorderen Kanälen ausgeben).
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ChannelSettings {
    pub mode: ChannelMode,
    /// Links und rechts vertauschen.
    pub swap_left_right: bool,
    /// Tieftonkanal (LFE) beim Heruntermischen in die vorderen Kanäle mischen statt verwerfen.
    pub mix_lfe: bool,
}

/// Mischmatrix `[Ausgang][Eingang]` von `input` nach `output`.
///
/// Regeln (Downmix nach dem verbreiteten ITU-R-BS.775-Schema): Vorhandene Positionen werden
/// direkt zugeordnet; Mitte → links+rechts (−3 dB); hintere/seitliche Kanäle → nächster
/// vorhandener Surround-Kanal, sonst vorne (−3 dB); LFE wird verworfen (optional −3 dB vorne).
/// Mono wird auf links und rechts dupliziert. Beim Heruntermischen wird so skaliert, dass keine
/// Ausgabezeile eine Summe > 1 hat.
pub fn mix_matrix(
    input: &[Speaker],
    output: &[Speaker],
    settings: &ChannelSettings,
) -> Vec<Vec<f32>> {
    const H: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let out_idx = |s: Speaker| output.iter().position(|o| *o == s);
    let mut m = vec![vec![0.0f32; input.len()]; output.len()];
    let front: Vec<usize> = [FrontLeft, FrontRight]
        .iter()
        .filter_map(|s| out_idx(*s))
        .collect();

    let route = |m: &mut Vec<Vec<f32>>, i: usize, targets: &[(Speaker, f32)]| -> bool {
        let hits: Vec<(usize, f32)> = targets
            .iter()
            .filter_map(|(s, g)| out_idx(*s).map(|o| (o, *g)))
            .collect();
        for (o, g) in &hits {
            m[*o][i] += g;
        }
        !hits.is_empty()
    };

    if settings.mode == ChannelMode::Mono || input.len() == 1 {
        // Mono (Quelle oder erzwungen): Mittelwert auf links+rechts, sonst auf Mitte/ersten Kanal.
        let g = if input.len() == 1 {
            1.0
        } else {
            1.0 / input.len() as f32
        };
        let targets: Vec<usize> = if front.len() == 2 {
            front.clone()
        } else {
            vec![out_idx(FrontCenter).unwrap_or(0)]
        };
        for o in targets {
            for v in m[o].iter_mut() {
                *v = g;
            }
        }
        return m;
    }

    for (i, sp) in input.iter().enumerate() {
        if let Some(o) = out_idx(*sp) {
            m[o][i] += 1.0;
            continue;
        }
        let _ = match sp {
            FrontCenter => route(&mut m, i, &[(FrontLeft, H), (FrontRight, H)]),
            Lfe => settings.mix_lfe && route(&mut m, i, &[(FrontLeft, H), (FrontRight, H)]),
            BackLeft => route(&mut m, i, &[(SideLeft, 1.0)]) || route(&mut m, i, &[(FrontLeft, H)]),
            BackRight => {
                route(&mut m, i, &[(SideRight, 1.0)]) || route(&mut m, i, &[(FrontRight, H)])
            }
            SideLeft => route(&mut m, i, &[(BackLeft, 1.0)]) || route(&mut m, i, &[(FrontLeft, H)]),
            SideRight => {
                route(&mut m, i, &[(BackRight, 1.0)]) || route(&mut m, i, &[(FrontRight, H)])
            }
            BackCenter => {
                route(&mut m, i, &[(BackLeft, H), (BackRight, H)])
                    || route(&mut m, i, &[(SideLeft, H), (SideRight, H)])
                    || route(&mut m, i, &[(FrontLeft, 0.5), (FrontRight, 0.5)])
            }
            FrontLeftCenter => {
                route(&mut m, i, &[(FrontLeft, 1.0)]) || route(&mut m, i, &[(FrontCenter, 1.0)])
            }
            FrontRightCenter => {
                route(&mut m, i, &[(FrontRight, 1.0)]) || route(&mut m, i, &[(FrontCenter, 1.0)])
            }
            FrontLeft | FrontRight => route(&mut m, i, &[(FrontCenter, H)]),
            Other(_) => i < output.len() && output[i] == *sp,
        };
    }

    // Übersteuerung beim Heruntermischen vermeiden (gleichmäßig, Balance bleibt erhalten).
    let max_row = m
        .iter()
        .map(|r| r.iter().sum::<f32>())
        .fold(0.0f32, f32::max);
    if max_row > 1.0 + 1e-6 {
        for v in m.iter_mut().flatten() {
            *v /= max_row;
        }
    }

    if settings.swap_left_right {
        if let (Some(l), Some(r)) = (out_idx(FrontLeft), out_idx(FrontRight)) {
            m.swap(l, r);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn stereo_identity() {
        let l = default_layout(2);
        let m = mix_matrix(&l, &l, &ChannelSettings::default());
        assert_eq!(m, vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
    }

    #[test]
    fn surround51_to_stereo() {
        let m = mix_matrix(
            &default_layout(6),
            &default_layout(2),
            &ChannelSettings::default(),
        );
        // Zeile links: FL 1, FC 0,707, BL 0,707 → Summe 2,414 → normiert
        let n = 1.0 + 2.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!(approx(m[0][0], 1.0 / n));
        assert!(approx(m[0][2], std::f32::consts::FRAC_1_SQRT_2 / n));
        assert!(approx(m[0][4], std::f32::consts::FRAC_1_SQRT_2 / n));
        assert_eq!(m[0][1], 0.0, "kein Rechts im linken Kanal");
        assert_eq!(m[0][3], 0.0, "LFE verworfen");
        assert_eq!(m[0][5], 0.0);
        let lfe = mix_matrix(
            &default_layout(6),
            &default_layout(2),
            &ChannelSettings {
                mix_lfe: true,
                ..Default::default()
            },
        );
        assert!(lfe[0][3] > 0.0 && lfe[1][3] > 0.0);
    }

    #[test]
    fn wave_51_to_alsa_51_reorders() {
        let m = mix_matrix(
            &default_layout(6),
            &output_layout(6, OutputOrder::Alsa),
            &ChannelSettings::default(),
        );
        // ALSA: FL FR RL RR FC LFE ← WAVE: FL FR FC LFE BL BR
        let expect = [0usize, 1, 4, 5, 2, 3];
        for (o, i) in expect.iter().enumerate() {
            for (col, g) in m[o].iter().enumerate() {
                assert_eq!(*g, if col == *i { 1.0 } else { 0.0 }, "Ausgang {o}");
            }
        }
    }

    #[test]
    fn mono_swap_and_upmix() {
        let m = mix_matrix(
            &default_layout(1),
            &default_layout(2),
            &ChannelSettings::default(),
        );
        assert_eq!(m, vec![vec![1.0], vec![1.0]]);
        let m = mix_matrix(
            &default_layout(2),
            &default_layout(2),
            &ChannelSettings {
                mode: ChannelMode::Mono,
                ..Default::default()
            },
        );
        assert_eq!(m, vec![vec![0.5, 0.5], vec![0.5, 0.5]]);
        let m = mix_matrix(
            &default_layout(2),
            &default_layout(2),
            &ChannelSettings {
                swap_left_right: true,
                ..Default::default()
            },
        );
        assert_eq!(m, vec![vec![0.0, 1.0], vec![1.0, 0.0]]);
        // Stereo auf 5.1: vorne, Rest still
        let m = mix_matrix(
            &default_layout(2),
            &default_layout(6),
            &ChannelSettings::default(),
        );
        assert_eq!(m[0], vec![1.0, 0.0]);
        assert_eq!(m[1], vec![0.0, 1.0]);
        assert!(m[2..].iter().flatten().all(|v| *v == 0.0));
    }

    #[test]
    fn surround71_to_51_folds_sides_into_back() {
        let m = mix_matrix(
            &default_layout(8),
            &default_layout(6),
            &ChannelSettings::default(),
        );
        // SL (Eingang 6) → BL (Ausgang 4), zusammen mit BL (Eingang 4); Zeilensumme 2 → normiert
        assert!(approx(m[4][4], 0.5) && approx(m[4][6], 0.5));
    }
}
