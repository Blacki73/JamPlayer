//! Zielformate und Encoder.
//!
//! WAV schreibt der Konverter selbst ([`crate::wav`]). Die übrigen Formate gehen an externe
//! Programme, die rohes PCM (vorzeichenbehaftet, Little Endian) über die Standardeingabe lesen:
//!
//! | Format | Programm | Paket (Debian) | Einstellung |
//! |---|---|---|---|
//! | FLAC | `flac` | `flac` | Stufe 0–8 |
//! | Ogg Vorbis | `oggenc` | `vorbis-tools` | Qualität −1…10 |
//! | MP3 | `lame` | `lame` | CBR 128–320 kbit/s oder VBR V0–V9 |
//! | Opus | `opusenc` | `opus-tools` | kbit/s |

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Art der MP3-Kodierung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mp3Mode {
    /// feste Bitrate in kbit/s (128…320)
    Cbr(u16),
    /// variable Bitrate, Qualität V0 (beste) … V9
    Vbr(u8),
}

/// Zielformat mit Einstellung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// 16 oder 24 bit
    Wav {
        bits: u8,
    },
    /// Stufe 0…8
    Flac {
        level: u8,
    },
    /// Qualität −1…10
    Vorbis {
        quality: i8,
    },
    Mp3(Mp3Mode),
    /// kbit/s (6…256)
    Opus {
        kbps: u16,
    },
}

/// Feste CBR-Stufen von `lame` ab 128 kbit/s.
pub const MP3_CBR: [u16; 6] = [128, 160, 192, 224, 256, 320];
/// Opus-Bitraten zur Auswahl.
pub const OPUS_KBPS: [u16; 9] = [32, 48, 64, 96, 128, 160, 192, 256, 320];

impl Format {
    /// Alle Formate in der Reihenfolge der Auswahl (mit Vorgaben).
    pub const ALL: [Format; 5] = [
        Format::Wav { bits: 16 },
        Format::Flac { level: 5 },
        Format::Vorbis { quality: 6 },
        Format::Mp3(Mp3Mode::Vbr(2)),
        Format::Opus { kbps: 128 },
    ];

    /// Kurzname (`wav`, `flac`, `vorbis`, `mp3`, `opus`), z. B. für Einstellungen.
    pub fn id(self) -> &'static str {
        match self {
            Format::Wav { .. } => "wav",
            Format::Flac { .. } => "flac",
            Format::Vorbis { .. } => "vorbis",
            Format::Mp3(_) => "mp3",
            Format::Opus { .. } => "opus",
        }
    }

    /// Angezeigter Name.
    pub fn name(self) -> &'static str {
        match self {
            Format::Wav { .. } => "WAV",
            Format::Flac { .. } => "FLAC",
            Format::Vorbis { .. } => "Ogg Vorbis",
            Format::Mp3(_) => "MP3",
            Format::Opus { .. } => "Opus",
        }
    }

    /// Dateiendung ohne Punkt.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Wav { .. } => "wav",
            Format::Flac { .. } => "flac",
            Format::Vorbis { .. } => "ogg",
            Format::Mp3(_) => "mp3",
            Format::Opus { .. } => "opus",
        }
    }

    /// Externes Programm (`None`: eigener WAV-Schreiber).
    pub fn program(self) -> Option<&'static str> {
        match self {
            Format::Wav { .. } => None,
            Format::Flac { .. } => Some("flac"),
            Format::Vorbis { .. } => Some("oggenc"),
            Format::Mp3(_) => Some("lame"),
            Format::Opus { .. } => Some("opusenc"),
        }
    }

    /// Debian-Paket mit dem Programm.
    pub fn package(self) -> Option<&'static str> {
        match self {
            Format::Wav { .. } => None,
            Format::Flac { .. } => Some("flac"),
            Format::Vorbis { .. } => Some("vorbis-tools"),
            Format::Mp3(_) => Some("lame"),
            Format::Opus { .. } => Some("opus-tools"),
        }
    }

    /// Werte in ihre Grenzen bringen.
    pub fn clamp(self) -> Format {
        match self {
            Format::Wav { bits } => Format::Wav {
                bits: if bits > 16 { 24 } else { 16 },
            },
            Format::Flac { level } => Format::Flac {
                level: level.min(8),
            },
            Format::Vorbis { quality } => Format::Vorbis {
                quality: quality.clamp(-1, 10),
            },
            Format::Mp3(Mp3Mode::Cbr(k)) => Format::Mp3(Mp3Mode::Cbr(k.clamp(128, 320))),
            Format::Mp3(Mp3Mode::Vbr(q)) => Format::Mp3(Mp3Mode::Vbr(q.min(9))),
            Format::Opus { kbps } => Format::Opus {
                kbps: kbps.clamp(6, 512),
            },
        }
    }

    /// Bits je Sample für den Encoder bei einer Quelle mit `source_bits` (soweit bekannt):
    /// WAV wie eingestellt; FLAC wie die Quelle (8 → 16, über 24 → 24, unbekannt → 16), damit
    /// verlustfrei bleibt, was verlustfrei war; die verlustbehafteten Formate 16 bit.
    pub fn bits(self, source_bits: Option<u32>) -> u8 {
        match self {
            Format::Wav { bits } => bits,
            Format::Flac { .. } => match source_bits {
                Some(b) if b > 16 => 24,
                _ => 16,
            },
            _ => 16,
        }
    }

    /// Höchste Kanalzahl, die das Ziel annimmt (MP3: Stereo; sonst abgemischt).
    pub fn max_channels(self) -> u16 {
        match self {
            Format::Mp3(_) => 2,
            Format::Flac { .. } | Format::Opus { .. } => 8,
            _ => 255,
        }
    }

    /// Argumente des Encoders für rohes PCM auf der Standardeingabe nach `out`.
    pub fn args(self, rate: u32, channels: u16, bits: u8, out: &Path) -> Vec<OsString> {
        let mut a: Vec<OsString> = Vec::new();
        let mut push = |s: String| a.push(s.into());
        match self {
            Format::Wav { .. } => {}
            Format::Flac { level } => {
                for s in [
                    "--silent".into(),
                    "--force".into(),
                    format!("-{level}"),
                    "--force-raw-format".into(),
                    "--endian=little".into(),
                    "--sign=signed".into(),
                    format!("--channels={channels}"),
                    format!("--bps={bits}"),
                    format!("--sample-rate={rate}"),
                    "-o".into(),
                ] {
                    push(s);
                }
            }
            Format::Vorbis { quality } => {
                for s in [
                    "--quiet".into(),
                    "--raw".into(),
                    format!("--raw-bits={bits}"),
                    format!("--raw-chan={channels}"),
                    format!("--raw-rate={rate}"),
                    "--raw-endianness=0".into(),
                    format!("--quality={quality}"),
                    "-o".into(),
                ] {
                    push(s);
                }
            }
            Format::Mp3(mode) => {
                for s in [
                    "--quiet".into(),
                    "-r".into(),
                    "-s".into(),
                    khz(rate),
                    "--bitwidth".into(),
                    bits.to_string(),
                    "--signed".into(),
                    "--little-endian".into(),
                ] {
                    push(s);
                }
                if channels == 1 {
                    push("-m".into());
                    push("m".into());
                }
                match mode {
                    Mp3Mode::Cbr(k) => {
                        push("--cbr".into());
                        push("-b".into());
                        push(k.to_string());
                    }
                    Mp3Mode::Vbr(q) => push(format!("-V{q}")),
                }
                // lame: Eingabe und Ausgabe als Positionsargumente
                push("-".into());
                a.push(out.as_os_str().to_owned());
                return a;
            }
            Format::Opus { kbps } => {
                for s in [
                    "--quiet".into(),
                    "--raw".into(),
                    "--raw-bits".into(),
                    bits.to_string(),
                    "--raw-rate".into(),
                    rate.to_string(),
                    "--raw-chan".into(),
                    channels.to_string(),
                    "--raw-endianness".into(),
                    "0".into(),
                    "--bitrate".into(),
                    kbps.to_string(),
                    "-".into(),
                ] {
                    push(s);
                }
                a.push(out.as_os_str().to_owned());
                return a;
            }
        }
        // flac/oggenc: `-o AUSGABE -`
        a.push(out.as_os_str().to_owned());
        a.push("-".into());
        a
    }
}

/// Abtastrate in kHz für `lame -s` (44100 → „44.1“).
fn khz(rate: u32) -> String {
    let s = format!("{:.3}", f64::from(rate) / 1000.0);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Gefundene Encoder (Programmname → Pfad).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Encoders {
    found: Vec<(&'static str, PathBuf)>,
}

impl Encoders {
    /// Im Suchpfad (`PATH`) nachsehen.
    pub fn detect() -> Encoders {
        let path = std::env::var_os("PATH").unwrap_or_default();
        Self::detect_in(&path)
    }

    /// In den Ordnern von `path` (Format wie `PATH`) nachsehen.
    pub fn detect_in(path: &std::ffi::OsStr) -> Encoders {
        let mut found = Vec::new();
        for prog in ["flac", "oggenc", "lame", "opusenc"] {
            if let Some(p) = std::env::split_paths(path)
                .map(|d| d.join(prog))
                .find(|p| is_executable(p))
            {
                found.push((prog, p));
            }
        }
        Encoders { found }
    }

    /// Nur die genannten Programme (Tests).
    pub fn only(progs: &[&'static str]) -> Encoders {
        Encoders {
            found: progs.iter().map(|p| (*p, PathBuf::from(p))).collect(),
        }
    }

    /// Programm für `f` (WAV: immer verfügbar, `None`).
    pub fn program(&self, f: Format) -> Option<&Path> {
        let prog = f.program()?;
        self.found
            .iter()
            .find(|(n, _)| *n == prog)
            .map(|(_, p)| p.as_path())
    }

    /// Ist `f` verfügbar?
    pub fn available(&self, f: Format) -> bool {
        f.program().is_none() || self.program(f).is_some()
    }
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_args() {
        let out = Path::new("/z/a b.flac");
        let a = Format::Flac { level: 8 }.args(44100, 2, 16, out);
        let s: Vec<_> = a.iter().map(|s| s.to_string_lossy().into_owned()).collect();
        assert!(s.contains(&"-8".to_owned()));
        assert!(s.contains(&"--bps=16".to_owned()));
        assert_eq!(s[s.len() - 2..], ["/z/a b.flac", "-"]);
        let s: Vec<_> = Format::Mp3(Mp3Mode::Cbr(320))
            .args(22050, 1, 16, Path::new("o.mp3"))
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            s,
            [
                "--quiet",
                "-r",
                "-s",
                "22.05",
                "--bitwidth",
                "16",
                "--signed",
                "--little-endian",
                "-m",
                "m",
                "--cbr",
                "-b",
                "320",
                "-",
                "o.mp3"
            ]
        );
        assert_eq!(khz(48000), "48");
        assert_eq!(khz(44100), "44.1");
        assert_eq!(Format::Vorbis { quality: 6 }.extension(), "ogg");
        assert_eq!(Format::Opus { kbps: 1 }.clamp(), Format::Opus { kbps: 6 });
        assert_eq!(Format::Flac { level: 3 }.bits(Some(24)), 24);
        assert_eq!(Format::Flac { level: 3 }.bits(Some(8)), 16);
        assert_eq!(Format::Flac { level: 3 }.bits(None), 16);
        assert_eq!(Format::Wav { bits: 24 }.bits(Some(16)), 24);
    }

    #[test]
    fn detection_in_folder() {
        let dir = std::env::temp_dir().join(format!("jam-conv-enc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("lame");
        std::fs::write(&f, "#!/bin/sh\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        // nicht ausführbar: zählt nicht
        std::fs::write(dir.join("flac"), "").unwrap();
        let e = Encoders::detect_in(dir.as_os_str());
        assert!(e.available(Format::Mp3(Mp3Mode::Vbr(2))));
        assert!(!e.available(Format::Flac { level: 5 }));
        assert!(e.available(Format::Wav { bits: 16 }));
        assert_eq!(e.program(Format::Mp3(Mp3Mode::Vbr(0))), Some(f.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
