//! Verlustbehaftete Formate (F3): Musepack SV8, AC-3/E-AC-3, DTS-Kern (auch in WAV, Matroska,
//! MP4) und – mit dem Feature `opus` – Opus. Alle Dateien selbst erzeugt: eigene WAVs, kodiert
//! mit `mpcenc`, `ffmpeg` (nur Testwerkzeug) und `opusenc`. Laufen über `make test-formats`.
//!
//! Prüfungen je Format:
//! - **Referenzvergleich:** gegen den Referenzdekoder (`mpcdec`, `opusdec`, `ffmpeg`), gleiche
//!   Länge, SNR über einer Schwelle (Begründung je Test).
//! - **Kennwerte gegen die Quelle:** Frequenz und Pegel eines Sinus je Kanal, Stille,
//!   SNR gegen das Quell-WAV (Verzögerung des Codecs ausgeglichen).
//! - Spulen (gleiche Samples wie beim Durchlauf), Gapless (Musepack, Opus), Kanalbelegung,
//!   Tags, beschädigte Dateien.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use jam_audio::{render_until_finished, AudioError, FileDecoder, Player};
use jam_core::{AudioSpec, Speaker, TrackId};

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("jam-ly-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self, f: &str) -> PathBuf {
        self.0.join(f)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Frequenzen und Amplituden je Kanal (WAVE-Reihenfolge; Kanal 4 = LFE bei 5.1).
const FREQ: [f64; 6] = [997.0, 1499.0, 701.0, 59.0, 1201.0, 1301.0];
const AMP: [f64; 6] = [0.5, 0.4, 0.4, 0.4, 0.3, 0.3];
/// Stille von … bis (Sekunden)
const SILENCE: (f64, f64) = (1.0, 1.5);

/// Testsignal: Sinus je Kanal, mit einer Stille in der Mitte.
#[derive(Clone, Copy)]
struct Src {
    rate: u32,
    ch: u16,
    secs: f64,
    /// Versatz in Frames (Fortsetzung für Gapless)
    offset: usize,
}

impl Src {
    fn frames(self) -> usize {
        (self.secs * f64::from(self.rate)) as usize
    }
    fn value(self, i: usize, c: usize) -> f64 {
        let t = i as f64 / f64::from(self.rate);
        if (SILENCE.0..SILENCE.1).contains(&t) {
            0.0
        } else {
            AMP[c] * (2.0 * std::f64::consts::PI * FREQ[c] * t).sin()
        }
    }
    /// 16-Bit-Samples, verschachtelt.
    fn samples(self) -> Vec<i16> {
        let mut v = Vec::new();
        for i in self.offset..self.offset + self.frames() {
            for c in 0..usize::from(self.ch) {
                v.push((self.value(i, c) * 32767.0).round() as i16);
            }
        }
        v
    }
    fn pcm(self) -> Pcm {
        Pcm {
            rate: self.rate,
            ch: usize::from(self.ch),
            data: self
                .samples()
                .iter()
                .map(|&s| f32::from(s) / 32768.0)
                .collect(),
        }
    }
    fn write_wav(self, path: &Path) {
        let data: Vec<u8> = self
            .samples()
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        write_wav(path, self.rate, self.ch, &data);
    }
}

/// WAV mit 16-Bit-PCM (bei mehr als zwei Kanälen WAVE_FORMAT_EXTENSIBLE, Maske 5.1 = 0x3F).
fn write_wav(path: &Path, rate: u32, ch: u16, data: &[u8]) {
    let block = ch * 2;
    let ext = ch > 2;
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&(if ext { 0xFFFEu16 } else { 1 }).to_le_bytes());
    fmt.extend_from_slice(&ch.to_le_bytes());
    fmt.extend_from_slice(&rate.to_le_bytes());
    fmt.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    fmt.extend_from_slice(&block.to_le_bytes());
    fmt.extend_from_slice(&16u16.to_le_bytes());
    if ext {
        fmt.extend_from_slice(&22u16.to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        fmt.extend_from_slice(&0x3Fu32.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(b"\x00\x00\x00\x00\x10\x00\x80\x00\x00\xaa\x00\x38\x9b\x71");
    }
    let mut f = Vec::new();
    f.extend_from_slice(b"RIFF");
    f.extend_from_slice(&((4 + 8 + fmt.len() + 8 + data.len()) as u32).to_le_bytes());
    f.extend_from_slice(b"WAVEfmt ");
    f.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
    f.extend_from_slice(&fmt);
    f.extend_from_slice(b"data");
    f.extend_from_slice(&(data.len() as u32).to_le_bytes());
    f.extend_from_slice(data);
    std::fs::write(path, f).unwrap();
}

/// Dekodierte Samples.
struct Pcm {
    rate: u32,
    ch: usize,
    data: Vec<f32>,
}

impl Pcm {
    fn frames(&self) -> usize {
        self.data.len() / self.ch
    }
    fn at(&self, i: usize, c: usize) -> f32 {
        self.data[i * self.ch + c]
    }
}

/// WAV lesen (16-Bit-PCM oder 32-Bit-Float, auch WAVE_FORMAT_EXTENSIBLE).
fn read_wav(p: &Path) -> Pcm {
    let b = std::fs::read(p).unwrap();
    let mut i = 12;
    let (mut rate, mut ch, mut bits, mut float) = (0, 0, 0, false);
    while i + 8 <= b.len() {
        let n = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        let c = &b[i + 8..(i + 8 + n).min(b.len())];
        match &b[i..i + 4] {
            b"fmt " => {
                let tag = u16::from_le_bytes([c[0], c[1]]);
                ch = usize::from(u16::from_le_bytes([c[2], c[3]]));
                rate = u32::from_le_bytes(c[4..8].try_into().unwrap());
                bits = u16::from_le_bytes([c[14], c[15]]);
                float = tag == 3 || (tag == 0xFFFE && c[24] == 3);
            }
            b"data" => {
                let data = if float {
                    c.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|&s| f32::from_le_bytes(s))
                        .collect()
                } else {
                    assert_eq!(bits, 16, "{}", p.display());
                    c.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&s| f32::from(i16::from_le_bytes(s)) / 32768.0)
                        .collect()
                };
                return Pcm { rate, ch, data };
            }
            _ => {}
        }
        i += 8 + n + (n & 1);
    }
    panic!("{}: kein data-Abschnitt", p.display());
}

fn run(tool: &str, args: &[&str]) {
    let st = Command::new(tool)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("{tool} nicht ausführbar ({e}) – siehe Containerfile"));
    assert!(
        st.status.success(),
        "{tool} {args:?}: {}{}",
        String::from_utf8_lossy(&st.stdout),
        String::from_utf8_lossy(&st.stderr)
    );
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn ffmpeg(args: &[&str]) {
    let mut a = vec!["-hide_banner", "-loglevel", "error", "-y"];
    a.extend_from_slice(args);
    run("ffmpeg", &a);
}

/// Referenz: mit ffmpeg zu 32-Bit-Float dekodieren.
fn ffmpeg_ref(p: &Path) -> Pcm {
    let out = p.with_extension(format!(
        "{}.ref.wav",
        p.extension().unwrap().to_str().unwrap()
    ));
    ffmpeg(&["-i", s(p), "-c:a", "pcm_f32le", s(&out)]);
    read_wav(&out)
}

fn open(p: &Path) -> Result<(FileDecoder, jam_core::TrackInfo), AudioError> {
    FileDecoder::open(p, TrackId(1))
}

fn decode(p: &Path) -> Pcm {
    let (mut d, info) = open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let mut data = Vec::new();
    while d.decode_next(&mut data).unwrap() {}
    Pcm {
        rate: info.source_spec.sample_rate,
        ch: usize::from(info.source_spec.channels),
        data,
    }
}

/// SNR (dB) von `got` gegen `want`, `got` um `lag` Frames verschoben (über alle Kanäle).
fn snr(got: &Pcm, want: &Pcm, lag: usize) -> f64 {
    assert_eq!(got.ch, want.ch);
    let n = want.frames().min(got.frames().saturating_sub(lag));
    let (mut sig, mut err) = (0.0f64, 0.0f64);
    for i in 0..n {
        for c in 0..want.ch {
            let x = f64::from(want.at(i, c));
            let y = f64::from(got.at(i + lag, c));
            sig += x * x;
            err += (x - y) * (x - y);
        }
    }
    10.0 * (sig / err.max(1e-20)).log10()
}

/// Verzögerung von `got` gegenüber der Quelle: kleinster Fehler in Kanal 0 über den Einsatz
/// nach der Stille (eindeutig auch bei einem Sinus).
fn delay(got: &Pcm, src: &Pcm, max: usize) -> usize {
    let edge = (SILENCE.1 * f64::from(src.rate)) as usize;
    let range = edge - 2000..edge + 4000;
    (0..=max)
        .min_by(|&a, &b| {
            let e = |lag: usize| -> f64 {
                range
                    .clone()
                    .map(|i| {
                        let d = f64::from(src.at(i, 0)) - f64::from(got.at(i + lag, 0));
                        d * d
                    })
                    .sum()
            };
            e(a).total_cmp(&e(b))
        })
        .unwrap()
}

/// Kennwerte gegen die Quelle: je Kanal Frequenz (Nulldurchgänge) und Pegel des Sinus,
/// Stille in der Pause, SNR ≥ `min_snr`. Liefert die gefundene Verzögerung.
fn check_against_source(name: &str, got: &Pcm, src: Src, max_delay: usize, min_snr: f64) -> usize {
    let want = src.pcm();
    assert_eq!(got.rate, want.rate, "{name}");
    assert_eq!(got.ch, want.ch, "{name}");
    let lag = delay(got, &want, max_delay);
    let rate = f64::from(src.rate);
    let steady = |a: f64, b: f64| (a * rate) as usize + lag..(b * rate) as usize + lag;
    for c in 0..got.ch {
        // Frequenz: Nulldurchgänge im eingeschwungenen Teil nach der Pause
        let r = steady(SILENCE.1 + 0.2, src.secs - 0.2);
        let secs = r.len() as f64 / rate;
        let xs: Vec<f32> = r.clone().map(|i| got.at(i, c)).collect();
        let crossings = xs
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        let f = crossings as f64 / 2.0 / secs;
        assert!(
            (f - FREQ[c]).abs() < FREQ[c] * 0.01 + 1.0,
            "{name} Kanal {c}: Frequenz {f:.1} statt {}",
            FREQ[c]
        );
        // Pegel: Effektivwert ≈ Amplitude/√2 (±0,5 dB)
        let rms = (xs.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / xs.len() as f64).sqrt();
        let db = 20.0 * (rms * 2f64.sqrt() / AMP[c]).log10();
        assert!(db.abs() < 0.5, "{name} Kanal {c}: Pegel {db:+.2} dB");
        // Stille (mit Abstand zu den Rändern: Nachschwingen der Filterbank)
        let r = steady(SILENCE.0 + 0.1, SILENCE.1 - 0.1);
        let peak = r.map(|i| got.at(i, c).abs()).fold(0.0f32, f32::max);
        assert!(peak < 1e-3, "{name} Kanal {c}: Stille mit Spitze {peak}");
    }
    let q = snr(got, &want, lag);
    assert!(
        q >= min_snr,
        "{name}: SNR gegen Quelle {q:.1} dB < {min_snr}"
    );
    lag
}

/// Gleiche Länge wie die Referenz und SNR ≥ `min`.
fn check_against_ref(name: &str, got: &Pcm, refr: &Pcm, min: f64) {
    assert_eq!((got.rate, got.ch), (refr.rate, refr.ch), "{name}");
    assert_eq!(got.frames(), refr.frames(), "{name}: Länge");
    let q = snr(got, refr, 0);
    assert!(q >= min, "{name}: SNR gegen Referenz {q:.1} dB < {min}");
}

/// Spulen: ab `target` dieselben Samples wie beim Durchlauf (Toleranz `tol`).
fn check_seek(p: &Path, all: &Pcm, tol: f32) {
    let (mut d, _) = open(p).unwrap();
    let n = all.frames() as u64;
    for target in [0, 1, 1535, 1536, 4000, n / 2 + 77, n - 3000, n - 100] {
        assert_eq!(d.seek_frame(target).unwrap(), target, "{}", p.display());
        let mut out = Vec::new();
        while out.len() < 64 * all.ch && d.decode_next(&mut out).unwrap() {}
        let t = target as usize;
        let k = (out.len() / all.ch).min(64).min(all.frames() - t);
        assert!(k > 0, "{} bei {target}: keine Ausgabe", p.display());
        for i in 0..k * all.ch {
            let (a, b) = (out[i], all.data[t * all.ch + i]);
            assert!(
                (a - b).abs() <= tol,
                "{} bei {target}+{i}: {a} statt {b}",
                p.display()
            );
        }
    }
    d.seek_frame(n).unwrap();
    assert!(!d.decode_next(&mut Vec::new()).unwrap(), "{}", p.display());
}

fn render(spec: AudioSpec, files: Vec<PathBuf>) -> Vec<f32> {
    let (player, mut pipe) = Player::offline(spec);
    player.set_playback(jam_core::PlaybackSettings::EXACT);
    player.sync();
    player.load(files);
    let mut out = Vec::new();
    render_until_finished(&player, &mut pipe, Duration::from_secs(30), |s| {
        out.extend_from_slice(s)
    })
    .unwrap();
    out
}

const S44: Src = Src {
    rate: 44_100,
    ch: 2,
    secs: 2.5,
    offset: 0,
};
const S48: Src = Src {
    rate: 48_000,
    ch: 2,
    secs: 2.5,
    offset: 0,
};
const C6: Src = Src {
    rate: 48_000,
    ch: 6,
    secs: 2.5,
    offset: 0,
};

const FIVE_ONE: [Speaker; 6] = [
    Speaker::FrontLeft,
    Speaker::FrontRight,
    Speaker::FrontCenter,
    Speaker::Lfe,
    Speaker::SideLeft,
    Speaker::SideRight,
];

/// Musepack SV8 (`mpcenc`): gegen `mpcdec` (16 Bit, daher ≥ 70 dB: Rundung auf 16 Bit
/// begrenzt den Abstand auf etwa 90 dB, gemessen 82 dB), gegen die Quelle ≥ 30 dB
/// (`--standard` ≈ 170 kbit/s; gemessen 43 dB auf Mischsignal), Länge exakt (Gapless).
#[test]
#[ignore = "benötigt mpcenc, mpcdec: make test-formats"]
fn musepack_matches_reference_and_source() {
    let dir = TempDir::new("mpc");
    let wav = dir.path("s.wav");
    S44.write_wav(&wav);
    let mpc = dir.path("s.mpc");
    run("mpcenc", &["--silent", "--overwrite", s(&wav), s(&mpc)]);
    let refw = dir.path("ref.wav");
    run("mpcdec", &[s(&mpc), s(&refw)]);
    let (_, info) = open(&mpc).unwrap();
    assert_eq!(info.source_spec, AudioSpec::new(44_100, 2));
    assert_eq!(
        info.duration,
        Some(S44.pcm().frames() as u64).map(|n| AudioSpec::new(44_100, 2).duration_of_frames(n))
    );
    let got = decode(&mpc);
    assert_eq!(got.frames(), S44.frames(), "gapless: genaue Länge");
    check_against_ref("mpc", &got, &read_wav(&refw), 70.0);
    let lag = check_against_source("mpc", &got, S44, 64, 30.0);
    assert_eq!(lag, 0, "Musepack ohne Verzögerung");
    check_seek(&mpc, &got, 0.0);
}

/// Musepack SV7 (H5, Rückfrage 445): Datei mit dem SV7-Kodierer von `oxideav-musepack`
/// erzeugt (kein `mppenc` im Container), gegen `mpcdec` (Referenzdekoder, kann SV7; 16 Bit,
/// daher ≥ 70 dB), gegen die Quelle ≥ 30 dB, Länge exakt, Spulen bitgleich zum Durchlauf,
/// mit ID3v2 davor. Beschädigte Datei: Fehler, keine Panik.
#[test]
#[ignore = "benötigt mpcdec: make test-formats"]
fn musepack_sv7_matches_reference_and_source() {
    use oxideav_musepack::sv7_pcm_encode::{encode_sv7_from_pcm_s16, Sv7EncoderSettings};
    let dir = TempDir::new("mpc7");
    for (src, idx) in [(S44, 0u8), (S48, 1)] {
        let enc = encode_sv7_from_pcm_s16(&src.samples(), 2, idx, &Sv7EncoderSettings::default())
            .unwrap();
        let mpc = dir.path(&format!("s{}.mpc", src.rate));
        std::fs::write(&mpc, &enc.bytes).unwrap();
        let refw = dir.path(&format!("ref{}.wav", src.rate));
        run("mpcdec", &[s(&mpc), s(&refw)]);
        let (_, info) = open(&mpc).unwrap();
        assert_eq!(info.source_spec, AudioSpec::new(src.rate, 2));
        let got = decode(&mpc);
        assert_eq!(got.frames(), src.frames(), "gapless: genaue Länge");
        check_against_ref("mpc7", &got, &read_wav(&refw), 70.0);
        let lag = check_against_source("mpc7", &got, src, 64, 30.0);
        assert_eq!(lag, 0, "Musepack SV7 ohne Verzögerung");
        check_seek(&mpc, &got, 0.0);
        // mit ID3v2 davor
        let mut tagged = b"ID3\x03\x00\x00\x00\x00\x00\x0a".to_vec();
        tagged.extend([0u8; 10]);
        tagged.extend_from_slice(&enc.bytes);
        let p = dir.path("tagged.mpc");
        std::fs::write(&p, &tagged).unwrap();
        assert_eq!(decode(&p).data, got.data);
    }
    // beschädigt: abgeschnitten und verfälscht
    let enc =
        encode_sv7_from_pcm_s16(&S44.samples(), 2, 0, &Sv7EncoderSettings::default()).unwrap();
    let p = dir.path("bad.mpc");
    std::fs::write(&p, &enc.bytes[..enc.bytes.len() / 2]).unwrap();
    assert!(open(&p).is_err());
    let mut bad = enc.bytes.clone();
    for b in bad.iter_mut().skip(100).step_by(13) {
        *b ^= 0xa5;
    }
    std::fs::write(&p, &bad).unwrap();
    if let Ok((mut d, _)) = open(&p) {
        let mut out = Vec::new();
        while let Ok(true) = d.decode_next(&mut out) {}
    }
}

/// Antwort 445: ReplayGain aus dem SV7-Kopf (Titel/Album: Verstärkung in 1/100 dB mit
/// Vorzeichen, Spitze auf 16-Bit-Skala; 0 = nicht gesetzt). Die Felder liegen in den
/// Kopfwörtern 3 und 4 (je 32 Bit, kleines Endian; erst Verstärkung, dann Spitze); die Lage
/// wird mit dem Kopfleser der Crate gegengeprüft.
#[test]
fn musepack_sv7_header_replay_gain() {
    use oxideav_musepack::sv7_header::Sv7HeaderFields;
    use oxideav_musepack::sv7_pcm_encode::{encode_sv7_from_pcm_s16, Sv7EncoderSettings};
    let dir = TempDir::new("mpc7rg");
    let enc =
        encode_sv7_from_pcm_s16(&S44.samples(), 2, 0, &Sv7EncoderSettings::default()).unwrap();
    // ohne Angaben: keine ReplayGain
    let plain = dir.path("plain.mpc");
    std::fs::write(&plain, &enc.bytes).unwrap();
    let (_, info) = open(&plain).unwrap();
    assert_eq!(info.replay_gain.track_gain_db, None);
    assert_eq!(info.replay_gain.album_gain_db, None);
    // Titel −3,5 dB, Spitze 0,5; Album +2,1 dB, Spitze 32767/32768
    let mut b = enc.bytes.clone();
    let word = |g: i16, p: u16| ((u32::from(g as u16) << 16) | u32::from(p)).to_le_bytes();
    b[12..16].copy_from_slice(&word(-350, 16384));
    b[16..20].copy_from_slice(&word(210, 32767));
    let h = Sv7HeaderFields::parse(&b).unwrap();
    assert_eq!(
        (h.title_gain, h.title_peak, h.album_gain, h.album_peak),
        ((-350i16) as u16, 16384, 210, 32767)
    );
    let gained = dir.path("gain.mpc");
    std::fs::write(&gained, &b).unwrap();
    let (_, info) = open(&gained).unwrap();
    let rg = info.replay_gain;
    assert!((rg.track_gain_db.unwrap() + 3.5).abs() < 1e-6, "{rg:?}");
    assert!((rg.album_gain_db.unwrap() - 2.1).abs() < 1e-6, "{rg:?}");
    assert!((rg.track_peak.unwrap() - 0.5).abs() < 1e-6, "{rg:?}");
    assert!(
        (rg.album_peak.unwrap() - 32767.0 / 32768.0).abs() < 1e-6,
        "{rg:?}"
    );
    // der Ton bleibt gleich (die Felder gehören nicht zu den Rahmen)
    assert_eq!(decode(&gained).data, decode(&plain).data);
}

/// Gapless: zwei aufeinanderfolgende Teile ergeben ohne Lücke die Länge des Ganzen und
/// klingen wie das Ganze am Übergang.
#[test]
#[ignore = "benötigt mpcenc: make test-formats"]
fn musepack_gapless_transition() {
    let dir = TempDir::new("mpcgap");
    let a = Src { secs: 1.3, ..S44 };
    let b = Src {
        secs: 1.7,
        offset: a.frames(),
        ..S44
    };
    let whole = Src { secs: 3.0, ..S44 };
    let mut files = Vec::new();
    for (n, part) in [("a", a), ("b", b)] {
        let wav = dir.path(&format!("{n}.wav"));
        part.write_wav(&wav);
        let mpc = dir.path(&format!("{n}.mpc"));
        run("mpcenc", &["--silent", "--overwrite", s(&wav), s(&mpc)]);
        files.push(mpc);
    }
    let out = render(S44.spec(), files);
    assert_eq!(out.len(), whole.frames() * 2);
    let got = Pcm {
        rate: 44_100,
        ch: 2,
        data: out,
    };
    // nur Kanal 0 und 1; SNR über das Ganze inklusive Übergang
    let q = snr(&got, &whole.pcm(), 0);
    assert!(q > 25.0, "Übergang: SNR {q:.1} dB");
}

impl Src {
    fn spec(self) -> AudioSpec {
        AudioSpec::new(self.rate, self.ch)
    }
}

/// Musepack: APEv2-Tags samt Cover (Lesen/Schreiben über die Dateiinfo), ReplayGain aus dem
/// Stromkopf (`mpcgain`).
#[test]
#[ignore = "benötigt mpcenc, mpcgain: make test-formats"]
fn musepack_tags_and_replay_gain() {
    use jam_tags::fileinfo::{self, Cover, TagFields};
    let dir = TempDir::new("mpctag");
    let wav = dir.path("t.wav");
    S44.write_wav(&wav);
    let mpc = dir.path("t.mpc");
    run(
        "mpcenc",
        &[
            "--silent",
            "--overwrite",
            "--artist",
            "Vom Encoder",
            s(&wav),
            s(&mpc),
        ],
    );
    let i = fileinfo::read(&mpc).unwrap();
    assert_eq!(i.format.as_deref(), Some("Musepack"));
    assert_eq!(i.tags.artist, "Vom Encoder");
    assert!(i.writable);
    let fields = TagFields {
        title: "Grüße".into(),
        artist: "Testband".into(),
        album: "Töne".into(),
        track: "3".into(),
        ..TagFields::default()
    };
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend(0..100u8);
    let cover = Cover {
        mime: Some("image/png".into()),
        data: png,
    };
    fileinfo::write_new(&mpc, &fields, Some(&cover)).unwrap();
    let i = fileinfo::read(&mpc).unwrap();
    assert_eq!(i.tags.title, "Grüße");
    assert_eq!(i.cover.as_ref().map(|c| &c.data), Some(&cover.data));
    let (_, info) = open(&mpc).unwrap();
    assert_eq!(info.title.as_deref(), Some("Grüße"));
    assert_eq!(info.track_number, Some(3));
    // ReplayGain: mpcgain schreibt in den Stromkopf
    run("mpcgain", &[s(&mpc)]);
    let (_, info) = open(&mpc).unwrap();
    let g = info
        .replay_gain
        .track_gain_db
        .expect("ReplayGain aus dem Kopf");
    // −6 dBFS-Sinus: deutlich lauter als der Bezugspegel → negative Verstärkung
    assert!((-20.0..0.0).contains(&g), "{g}");
    let p = info.replay_gain.track_peak.expect("Spitze");
    assert!((0.4..0.6).contains(&p), "Spitze {p}");
    assert_eq!(decode(&mpc).frames(), S44.frames(), "Audio unverändert");
}

/// AC-3 (Stereo 192 kbit/s, 5.1 448 kbit/s) und E-AC-3 (128/384 kbit/s) aus `ffmpeg`:
/// gegen `ffmpeg` ≥ 60 dB (beide sind Gleitkomma-Dekoder nach A/52; Unterschiede durch Dither
/// und Rundung, gemessen 68–79 dB), gegen die Quelle ≥ 40 dB (gemessen ≥ 54 dB), Kennwerte,
/// 5.1-Belegung, Spulen.
#[test]
#[ignore = "benötigt ffmpeg: make test-formats"]
fn ac3_and_eac3_match_reference_and_source() {
    let dir = TempDir::new("ac3");
    for (name, src, codec, rate) in [
        ("s.ac3", S48, "ac3", "192k"),
        ("c6.ac3", C6, "ac3", "448k"),
        ("s.eac3", S48, "eac3", "128k"),
        ("c6.eac3", C6, "eac3", "384k"),
    ] {
        let wav = dir.path(&format!("{name}.wav"));
        src.write_wav(&wav);
        let p = dir.path(name);
        ffmpeg(&["-i", s(&wav), "-c:a", codec, "-b:a", rate, s(&p)]);
        let (_, info) = open(&p).unwrap();
        assert_eq!(info.source_spec, src.spec(), "{name}");
        if src.ch == 6 {
            assert_eq!(info.channel_layout, FIVE_ONE, "{name}");
        }
        let got = decode(&p);
        check_against_ref(name, &got, &ffmpeg_ref(&p), 60.0);
        let lag = check_against_source(name, &got, src, 2048, 40.0);
        assert_eq!(lag, 256, "{name}: Verzögerung des Codecs");
        assert_eq!(
            info.duration,
            Some(src.spec().duration_of_frames(got.frames() as u64))
        );
        check_seek(&p, &got, 1e-4);
    }
}

/// AC-3 und DTS als Spur in Matroska und MP4 (Demuxer von symphonia, eigener Paketdekoder).
#[test]
#[ignore = "benötigt ffmpeg: make test-formats"]
fn ac3_and_dts_tracks_in_containers() {
    let dir = TempDir::new("box");
    let wav = dir.path("c6.wav");
    C6.write_wav(&wav);
    for (name, args) in [
        ("c6.mka", vec!["-c:a", "ac3", "-b:a", "448k"]),
        ("c6.mp4", vec!["-c:a", "ac3", "-b:a", "448k"]),
        ("c6e.mka", vec!["-c:a", "eac3", "-b:a", "384k"]),
        (
            "c6d.mka",
            vec!["-strict", "-2", "-c:a", "dca", "-b:a", "1509k"],
        ),
    ] {
        let p = dir.path(name);
        let mut a = vec!["-i", s(&wav)];
        a.extend(args);
        a.push(s(&p));
        ffmpeg(&a);
        let (mut d, info) = open(&p).unwrap();
        assert_eq!(info.source_spec, C6.spec(), "{name}");
        assert_eq!(info.channel_layout, FIVE_ONE, "{name}");
        let got = decode(&p);
        let refr = ffmpeg_ref(&p);
        // Behälter kürzen ggf. am Ende anders: über die gemeinsame Länge vergleichen
        let n = got.frames().min(refr.frames());
        assert!(n + 2048 >= refr.frames(), "{name}: zu kurz ({n})");
        // MP4: ffmpeg wendet die Editliste (Vorlauf) an, symphonia nicht
        let (la, lb) = (delay(&got, &refr, 2048), delay(&refr, &got, 2048));
        let q = snr(&got, &refr, la).max(snr(&refr, &got, lb));
        assert!(
            q >= 60.0,
            "{name}: SNR gegen Referenz {q:.1} dB (Längen {} / {}, Versatz {la}/{lb})",
            got.frames(),
            refr.frames()
        );
        if name != "c6d.mka" {
            // (DTS: LFE vom Encoder gedämpft, Kennwerte im DTS-Test ohne LFE)
            check_against_source(name, &got, C6, 2048, 40.0);
        }
        // Spulen über symphonia
        let t = d.seek(Duration::from_millis(1800)).unwrap();
        assert!((t.as_secs_f64() - 1.8).abs() < 0.01, "{name}: {t:?}");
        let mut out = Vec::new();
        assert!(d.decode_next(&mut out).unwrap());
    }
}

/// DTS in 16 Bit (big endian) mit 14 Nutzbits je Wort verpacken, je Rahmen auf ganze Wörter
/// aufgefüllt (Form der „DTS-CD“), dann little endian.
fn pack14_le(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut p = 0;
    while p + 10 <= raw.len() {
        // FSIZE: Bits 46..59 des Kopfes
        let b = &raw[p..];
        let fsize =
            ((usize::from(b[5] & 3) << 12) | (usize::from(b[6]) << 4) | usize::from(b[7] >> 4)) + 1;
        let frame = &raw[p..(p + fsize).min(raw.len())];
        let (mut acc, mut n) = (0u64, 0);
        for &b in frame {
            acc = (acc << 8) | u64::from(b);
            n += 8;
            while n >= 14 {
                n -= 14;
                let v = ((acc >> n) & 0x3FFF) as u16;
                let v = if v & 0x2000 != 0 { v | 0xC000 } else { v };
                out.extend(v.to_le_bytes());
            }
        }
        if n > 0 {
            let v = ((acc << (14 - n)) & 0x3FFF) as u16;
            let v = if v & 0x2000 != 0 { v | 0xC000 } else { v };
            out.extend(v.to_le_bytes());
        }
        p += fsize;
    }
    out
}

/// DTS-Kern (`ffmpeg`, Stereo und 5.1): gegen `ffmpeg` ≥ 90 dB (gleicher Rechenweg in
/// Festkomma-naher Gleitkommaform, gemessen 121 dB), gegen die Quelle ≥ 40 dB, Kennwerte
/// (LFE ausgenommen: der Encoder von ffmpeg dämpft ihn), 5.1 aus der Stromreihenfolge
/// C L R SL SR LFE in WAVE-Reihenfolge, Spulen. Dazu DTS in WAV (14 und 16 Bit).
#[test]
#[ignore = "benötigt ffmpeg: make test-formats"]
fn dts_matches_reference_and_source() {
    let dir = TempDir::new("dts");
    for (name, src, rate) in [("s.dts", S48, "768k"), ("c6.dts", C6, "1509k")] {
        let wav = dir.path(&format!("{name}.wav"));
        src.write_wav(&wav);
        let p = dir.path(name);
        ffmpeg(&[
            "-i",
            s(&wav),
            "-strict",
            "-2",
            "-c:a",
            "dca",
            "-b:a",
            rate,
            s(&p),
        ]);
        let (_, info) = open(&p).unwrap();
        assert_eq!(info.source_spec, src.spec(), "{name}");
        if src.ch == 6 {
            assert_eq!(info.channel_layout, FIVE_ONE, "{name}");
        }
        let got = decode(&p);
        check_against_ref(name, &got, &ffmpeg_ref(&p), 90.0);
        if src.ch == 2 {
            let lag = check_against_source(name, &got, src, 2048, 40.0);
            assert_eq!(lag, 512, "{name}: Verzögerung des Codecs");
        } else {
            // ohne LFE (Kanal 3): ffmpeg kodiert ihn nur grob
            let keep = [0usize, 1, 2, 4, 5];
            let strip = |p: &Pcm| Pcm {
                rate: p.rate,
                ch: 5,
                data: (0..p.frames())
                    .flat_map(|i| keep.iter().map(move |&c| (i, c)))
                    .map(|(i, c)| p.at(i, c))
                    .collect(),
            };
            let g5 = strip(&got);
            let s5 = strip(&src.pcm());
            let lag = delay(&g5, &s5, 2048);
            assert_eq!(lag, 512);
            let q = snr(&g5, &s5, lag);
            assert!(q >= 40.0, "{name}: SNR {q:.1}");
        }
        check_seek(&p, &got, 1e-4);
    }
    // DTS in WAV: 44,1 kHz 5.1, 14 Bit („DTS-CD“) und 16 Bit roh, je little endian
    let src = Src { rate: 44_100, ..C6 };
    let wav = dir.path("c6_44.wav");
    src.write_wav(&wav);
    let raw = dir.path("c6_44.dts");
    ffmpeg(&[
        "-i",
        s(&wav),
        "-strict",
        "-2",
        "-c:a",
        "dca",
        "-b:a",
        "1411k",
        s(&raw),
    ]);
    let want = decode(&raw);
    let bytes = std::fs::read(&raw).unwrap();
    let le16: Vec<u8> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .flat_map(|w| [w[1], w[0]])
        .collect();
    for (name, data) in [("dts14.wav", pack14_le(&bytes)), ("dts16.wav", le16)] {
        let p = dir.path(name);
        write_wav(&p, 44_100, 2, &data);
        let (_, info) = open(&p).unwrap();
        assert_eq!(info.source_spec, src.spec(), "{name}");
        assert_eq!(info.channel_layout, FIVE_ONE, "{name}");
        let got = decode(&p);
        assert_eq!(got.frames(), want.frames(), "{name}");
        assert_eq!(got.data, want.data, "{name}: wie der rohe Strom");
        let i = jam_tags::fileinfo::read(&p).unwrap();
        assert_eq!(i.channels, Some(6), "{name}: Dateiinfo");
        assert_eq!(i.format.as_deref(), Some("DTS (in WAV)"), "{name}");
    }
}

/// Dateiinfo der Elementarströme: Format, Rate, Kanäle, Dauer, Bitrate aus den Köpfen.
#[test]
#[ignore = "benötigt ffmpeg: make test-formats"]
fn elementary_file_info() {
    let dir = TempDir::new("info");
    let wav = dir.path("c6.wav");
    C6.write_wav(&wav);
    for (name, args, fmt, kbit) in [
        (
            "x.ac3",
            vec!["-c:a", "ac3", "-b:a", "448k"],
            "AC-3 (Dolby Digital)",
            448,
        ),
        (
            "x.eac3",
            vec!["-c:a", "eac3", "-b:a", "384k"],
            "E-AC-3 (Dolby Digital Plus)",
            384,
        ),
        (
            "x.dts",
            vec!["-strict", "-2", "-c:a", "dca", "-b:a", "1509k"],
            "DTS",
            1509,
        ),
    ] {
        let p = dir.path(name);
        let mut a = vec!["-i", s(&wav)];
        a.extend(args);
        a.push(s(&p));
        ffmpeg(&a);
        let i = jam_tags::fileinfo::read(&p).unwrap();
        assert_eq!(i.format.as_deref(), Some(fmt), "{name}");
        assert_eq!(i.sample_rate, Some(48_000), "{name}");
        assert_eq!(i.channels, Some(6), "{name}");
        assert!(!i.writable, "{name}: keine Tags");
        let d = i.duration.unwrap().as_secs_f64();
        assert!((d - 2.5).abs() < 0.05, "{name}: Dauer {d}");
        let b = i.bitrate.unwrap();
        assert!(
            b.abs_diff(kbit) <= kbit / 50 + 2,
            "{name}: Bitrate {b} statt {kbit}"
        );
    }
}

/// Gekürzte und verfälschte Dateien: Fehler oder Ausgabe, keine Panik.
#[test]
#[ignore = "benötigt ffmpeg, mpcenc: make test-formats"]
fn damaged_files_do_not_panic() {
    let dir = TempDir::new("bad");
    let wav = dir.path("s.wav");
    S48.write_wav(&wav);
    let w44 = dir.path("s44.wav");
    S44.write_wav(&w44);
    let ac3 = dir.path("s.ac3");
    ffmpeg(&["-i", s(&wav), "-c:a", "ac3", s(&ac3)]);
    let dts = dir.path("s.dts");
    ffmpeg(&["-i", s(&wav), "-strict", "-2", "-c:a", "dca", s(&dts)]);
    let mpc = dir.path("s.mpc");
    run("mpcenc", &["--silent", "--overwrite", s(&w44), s(&mpc)]);
    for f in [&ac3, &dts, &mpc] {
        let good = std::fs::read(f).unwrap();
        let len = good.len();
        for (k, bad) in [
            good[..len / 2].to_vec(),
            good[..len - 7].to_vec(),
            {
                let mut b = good.clone();
                for x in &mut b[len / 3..len / 3 + 300] {
                    *x ^= 0x5A;
                }
                b
            },
            {
                let mut b = good.clone();
                b.truncate(40);
                b
            },
        ]
        .into_iter()
        .enumerate()
        {
            let p = dir.path(&format!(
                "bad{k}.{}",
                f.extension().unwrap().to_str().unwrap()
            ));
            std::fs::write(&p, &bad).unwrap();
            if let Ok((mut d, _)) = open(&p) {
                let mut out = Vec::new();
                let mut guard = 0;
                while let Ok(true) = d.decode_next(&mut out) {
                    guard += 1;
                    assert!(guard < 100_000);
                }
                let _ = d.seek_frame(1000);
            }
        }
    }
}

/// Mit abgeschaltetem Feature `opus` (`--no-default-features`): Opus wird abgelehnt, nicht
/// falsch abgespielt.
#[cfg(not(feature = "opus"))]
#[test]
#[ignore = "benötigt opusenc: make test-formats"]
fn opus_without_feature_is_rejected() {
    let dir = TempDir::new("opusoff");
    let wav = dir.path("s.wav");
    S48.write_wav(&wav);
    let p = dir.path("s.opus");
    run("opusenc", &["--quiet", s(&wav), s(&p)]);
    assert!(matches!(open(&p), Err(AudioError::Unsupported(_))));
}

/// Opus (`symphonia-opus`, Feature `opus`, Vorgabe an): gegen `opusdec --float` ≥ 80 dB
/// (dieselbe Gleitkomma-Rechnung, gemessen 135 dB), 5.1 gegen `ffmpeg` (libopus) ≥ 70 dB
/// (gemessen 80 dB), gegen die Quelle ≥ 30 dB bei 128 kbit/s (gemessen 41 dB auf Mischsignal),
/// genaue Länge (Vorlauf `pre-skip` und Nachlauf gekürzt), Kennwerte, Spulen, Gapless.
#[cfg(feature = "opus")]
#[test]
#[ignore = "benötigt opusenc, opusdec, ffmpeg: make test-formats"]
fn opus_matches_reference_and_source() {
    let dir = TempDir::new("opus");
    let wav = dir.path("s.wav");
    S48.write_wav(&wav);
    let p = dir.path("s.opus");
    run("opusenc", &["--quiet", "--bitrate", "128", s(&wav), s(&p)]);
    let refw = dir.path("ref.wav");
    run("opusdec", &["--quiet", "--float", s(&p), s(&refw)]);
    let got = decode(&p);
    assert_eq!(got.frames(), S48.frames(), "Vor-/Nachlauf gekürzt");
    check_against_ref("opus", &got, &read_wav(&refw), 80.0);
    let lag = check_against_source("opus", &got, S48, 64, 30.0);
    assert_eq!(lag, 0);
    // nach dem Sprung mit Vorlauf: eingeschwungen, aber nicht bitgleich
    check_seek(&p, &got, 1e-3);
    // 5.1 (Vorbis-Kanalfolge → WAVE-Reihenfolge)
    let w6 = dir.path("c6.wav");
    C6.write_wav(&w6);
    let p6 = dir.path("c6.opus");
    run("opusenc", &["--quiet", "--bitrate", "320", s(&w6), s(&p6)]);
    let (_, info) = open(&p6).unwrap();
    assert_eq!(info.source_spec, C6.spec());
    let g6 = decode(&p6);
    check_against_ref("opus 5.1", &g6, &ffmpeg_ref(&p6), 70.0);
    let s5: Vec<usize> = vec![0, 1, 2, 4, 5];
    let strip = |p: &Pcm| Pcm {
        rate: p.rate,
        ch: 5,
        data: (0..p.frames())
            .flat_map(|i| s5.iter().map(move |&c| (i, c)))
            .map(|(i, c)| p.at(i, c))
            .collect(),
    };
    let q = snr(&strip(&g6), &strip(&C6.pcm()), 0);
    assert!(q >= 25.0, "opus 5.1 gegen Quelle {q:.1} dB");
    // Gapless
    let a = Src { secs: 1.3, ..S48 };
    let b = Src {
        secs: 1.7,
        offset: a.frames(),
        ..S48
    };
    let mut files = Vec::new();
    for (n, part) in [("a", a), ("b", b)] {
        let w = dir.path(&format!("{n}.wav"));
        part.write_wav(&w);
        let o = dir.path(&format!("{n}.opus"));
        run("opusenc", &["--quiet", s(&w), s(&o)]);
        files.push(o);
    }
    let out = render(S48.spec(), files);
    assert_eq!(out.len(), (a.frames() + b.frames()) * 2, "Gapless-Länge");
}

/// Opus-Tags: Vorbis-Kommentare, Bild (`METADATA_BLOCK_PICTURE`), R128-Gain als ReplayGain.
#[cfg(feature = "opus")]
#[test]
#[ignore = "benötigt opusenc: make test-formats"]
fn opus_tags_picture_and_r128() {
    let dir = TempDir::new("opustag");
    let wav = dir.path("s.wav");
    S48.write_wav(&wav);
    // kleines gültiges PNG (1×1)
    let png: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x02\0\0\0\x90wS\xde\0\0\0\x0cIDATx\x9cc\xf8\xcf\xc0\0\0\x03\x01\x01\0\xc9\xfe\x92\xef\0\0\0\0IEND\xaeB`\x82";
    let pic = dir.path("c.png");
    std::fs::write(&pic, png).unwrap();
    let p = dir.path("t.opus");
    run(
        "opusenc",
        &[
            "--quiet",
            "--title",
            "Grüße",
            "--artist",
            "Testband",
            "--comment",
            "R128_TRACK_GAIN=-1280",
            "--picture",
            s(&pic),
            s(&wav),
            s(&p),
        ],
    );
    let (_, info) = open(&p).unwrap();
    assert_eq!(info.title.as_deref(), Some("Grüße"));
    assert_eq!(info.artist.as_deref(), Some("Testband"));
    // −5 dB gegen −23 LUFS = 0 dB gegen −18 LUFS
    assert_eq!(info.replay_gain.track_gain_db, Some(0.0));
    let i = jam_tags::fileinfo::read(&p).unwrap();
    assert_eq!(i.tags.title, "Grüße");
    assert_eq!(i.cover.as_ref().map(|c| c.data.as_slice()), Some(png));
    assert_eq!(i.replay_gain.0.as_deref(), Some("+0.00 dB"));
}
