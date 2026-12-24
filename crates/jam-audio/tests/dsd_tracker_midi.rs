//! F4: DSD (DSF/DSDIFF), Tracker-Module (MOD/S3M/XM/IT) und MIDI mit SoundFont. Alle
//! Testdateien entstehen hier im Code: DSD aus einem eigenen Sigma-Delta-Modulator (2. Ordnung)
//! über einem Sinus, Module mit einem Sinus-Sample und einer Note, MIDI mit einer
//! Mini-SoundFont (ein Sinus-Sample). Geprüft werden Kennwerte (Frequenz, Pegel, Stille,
//! Länge) und Spulen.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use jam_audio::formats::{set_options, DsdRate, FormatOptions};
use jam_audio::{AudioError, FileDecoder};
use jam_core::TrackId;

mod synth;
use synth::*;

/// Die Format-Einstellungen gelten prozessweit: Tests, die sie setzen, laufen nacheinander.
static OPTIONS: Mutex<()> = Mutex::new(());

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-f4-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        TempDir(d)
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

struct Pcm {
    rate: u32,
    ch: usize,
    data: Vec<f32>,
}

impl Pcm {
    fn frames(&self) -> usize {
        self.data.len() / self.ch
    }
    fn channel(&self, c: usize, from: f64, to: f64) -> Vec<f32> {
        let a = (from * f64::from(self.rate)) as usize;
        let b = ((to * f64::from(self.rate)) as usize).min(self.frames());
        (a..b).map(|i| self.data[i * self.ch + c]).collect()
    }
}

fn decode(p: &Path) -> Pcm {
    let (mut d, _) = FileDecoder::open(p, TrackId(0)).unwrap();
    let mut data = Vec::new();
    while d.decode_next(&mut data).unwrap() {}
    Pcm {
        rate: d.spec().sample_rate,
        ch: usize::from(d.spec().channels),
        data,
    }
}

/// Frequenz aus den steigenden Nulldurchgängen (linear interpoliert).
fn freq(x: &[f32], rate: u32) -> f64 {
    let mut ups = Vec::new();
    for i in 1..x.len() {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            let f = f64::from(-x[i - 1]) / f64::from(x[i] - x[i - 1]);
            ups.push((i - 1) as f64 + f);
        }
    }
    assert!(ups.len() > 2, "kein Ton");
    (ups.len() - 1) as f64 * f64::from(rate) / (ups[ups.len() - 1] - ups[0])
}

/// Amplitude eines Sinus aus dem Effektivwert.
fn amp(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
        * std::f64::consts::SQRT_2
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

fn check_seek(p: &Path, all: &Pcm, targets: &[u64]) {
    let (mut d, _) = FileDecoder::open(p, TrackId(0)).unwrap();
    for &t in targets {
        let got = d.seek_frame(t).unwrap();
        assert_eq!(got, t, "Ziel {t}");
        let mut out = Vec::new();
        while out.len() < 3000 * all.ch && d.decode_next(&mut out).unwrap() {}
        let n = out
            .len()
            .min((all.frames() - t as usize) * all.ch)
            .min(3000 * all.ch);
        assert!(n > 0 || t as usize == all.frames());
        for i in 0..n {
            assert!(
                (out[i] - all.data[t as usize * all.ch + i]).abs() <= 1e-6,
                "Ziel {t}, Sample {i}"
            );
        }
    }
}

/// DSF und DSDIFF (DSD64, Stereo): Länge, Frequenz, Pegel −6,02 dB bei 50 % Modulation,
/// Stille, Abstand zum idealen Sinus, beide Zielraten, beide Behälter gleich, Spulen,
/// Lautsprecher, Tags (ID3v2, DSDIFF `DIIN`), DST nur gemeldet.
#[test]
fn dsd_to_pcm() {
    let _g = OPTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let dir = TempDir::new("dsd");
    let bits = dsd_bits(1.0);
    let n = bits[0].len() as u64;
    let dsf = dir.path("a.dsf");
    write_dsf(&dsf, &bits, &id3("DSD-Titel", "DSD-Band"));
    let dff = dir.path("a.dff");
    write_dff(&dff, &bits, "Titel aus DIIN", &[], false);
    for (rate, factor) in [(DsdRate::X2, 2u32), (DsdRate::X4, 4)] {
        set_options(FormatOptions {
            dsd_rate: rate,
            ..FormatOptions::default()
        });
        let out = 44_100 * factor;
        let d = u64::from(DSD64 / out);
        let a = decode(&dsf);
        assert_eq!((a.rate, a.ch), (out, 2));
        assert_eq!(a.frames() as u64, n.div_ceil(d), "Länge {out}");
        for (c, &f) in DSD_FREQ.iter().enumerate() {
            let x = a.channel(c, 0.4, 0.9);
            let got = freq(&x, out);
            assert!((got / f - 1.0).abs() < 1e-3, "{out} Kanal {c}: {got} Hz");
            let lvl = db(amp(&x));
            assert!(
                (lvl + 6.0206).abs() < 0.1,
                "{out} Kanal {c}: Pegel {lvl} dB"
            );
            // Stille (Modulator ohne Eingang), mit Abstand zum Filter-Einschwingen
            let s = a.channel(c, 0.02, DSD_SILENCE - 0.02);
            assert!(peak(&s) < 1e-3, "{out} Kanal {c}: Stille {}", peak(&s));
            // gegen den idealen Sinus (Ausgabe m liegt bei DSD-Sample m·D)
            let (mut sig, mut err) = (0.0, 0.0);
            for m in (0.3 * f64::from(out)) as usize..(0.95 * f64::from(out)) as usize {
                let t = (m as u64 * d) as f64 / f64::from(DSD64);
                let want = 0.5 * (std::f64::consts::TAU * f * t).sin();
                sig += want * want;
                err += (f64::from(a.data[m * 2 + c]) - want).powi(2);
            }
            let snr = 10.0 * (sig / err).log10();
            // Grenze ist das Rauschen des Modulators (2. Ordnung, 64-fach) bis zur
            // Filterkante 20 bzw. 40 kHz: gemessen 63 dB (88,2 kHz) bzw. 48 dB (176,4 kHz);
            // schon 1 DSD-Sample Versatz kostet 10 dB (Prüfung der Verzögerung)
            let min = if factor == 2 { 60.0 } else { 45.0 };
            assert!(snr >= min, "{out} Kanal {c}: SNR {snr:.1} dB");
        }
        // „DSD +6 dB“ (F6c): jedes Sample über die Begrenzer-Kennlinie, nie ≥ 1
        set_options(FormatOptions {
            dsd_rate: rate,
            dsd_boost: true,
            ..FormatOptions::default()
        });
        let boosted = decode(&dsf);
        assert_eq!(boosted.data.len(), a.data.len());
        assert!(boosted
            .data
            .iter()
            .zip(&a.data)
            .all(|(&b, &x)| b == jam_audio::dsd::boost(x) && b.abs() < 1.0));
        let lvl = db(amp(&boosted.channel(0, 0.4, 0.9)));
        assert!(lvl > -1.5 && lvl < 0.0, "+6 dB: Pegel {lvl} dB");
        set_options(FormatOptions {
            dsd_rate: rate,
            ..FormatOptions::default()
        });
        // DSDIFF (MSB zuerst, Bytes abwechselnd) liefert dasselbe
        let b = decode(&dff);
        assert_eq!(b.rate, a.rate);
        assert_eq!(b.data, a.data, "DSF und DSDIFF verschieden ({out})");
        check_seek(
            &dsf,
            &a,
            &[0, 1, 777, a.frames() as u64 / 2, a.frames() as u64 - 10],
        );
        check_seek(&dff, &b, &[5000, 3]);
    }
    let (_, info) = FileDecoder::open(&dsf, TrackId(0)).unwrap();
    assert_eq!(info.title.as_deref(), Some("DSD-Titel"));
    assert_eq!(info.artist.as_deref(), Some("DSD-Band"));
    assert_eq!(info.channel_layout.len(), 2);
    let fi = jam_tags::fileinfo::read(&dsf).unwrap();
    assert_eq!(fi.format.as_deref(), Some("DSF (DSD64)"));
    assert_eq!(
        (fi.sample_rate, fi.bit_depth, fi.channels),
        (Some(DSD64), Some(1), Some(2))
    );
    assert!((fi.duration.unwrap().as_secs_f64() - 1.0).abs() < 1e-6);
    // F6c (Antwort 397): ID3v2 in DSF schreibbar, Audiodaten unverändert; DSDIFF nicht
    assert!(fi.writable);
    let before = decode(&dsf);
    let mut fields = fi.tags.clone();
    fields.title = "Neuer längerer DSD-Titel".into();
    fields.album = "Album".into();
    let stamp = jam_tags::fileinfo::Stamp::of(&dsf).unwrap();
    jam_tags::fileinfo::write_tags(&dsf, stamp, &fields).unwrap();
    let fi2 = jam_tags::fileinfo::read(&dsf).unwrap();
    assert_eq!(fi2.tags.title, "Neuer längerer DSD-Titel");
    assert_eq!(
        (fi2.tags.artist.as_str(), fi2.tags.album.as_str()),
        ("DSD-Band", "Album")
    );
    let parsed = jam_tags::dsd::parse(&dsf).unwrap();
    let (pos, len) = parsed.id3.unwrap();
    assert_eq!(pos + len, std::fs::metadata(&dsf).unwrap().len());
    assert_eq!(decode(&dsf).data, before.data);
    // kürzer schreiben: Datei schrumpft wieder
    fields.title = "K".into();
    fields.album.clear();
    let stamp = jam_tags::fileinfo::Stamp::of(&dsf).unwrap();
    jam_tags::fileinfo::write_tags(&dsf, stamp, &fields).unwrap();
    assert_eq!(jam_tags::fileinfo::read(&dsf).unwrap().tags.title, "K");
    assert!(std::fs::metadata(&dsf).unwrap().len() < pos + len);
    assert_eq!(decode(&dsf).data, before.data);
    let fi = jam_tags::fileinfo::read(&dff).unwrap();
    assert!(!fi.writable);
    let stamp = jam_tags::fileinfo::Stamp::of(&dff).unwrap();
    assert!(matches!(
        jam_tags::fileinfo::write_tags(&dff, stamp, &fields),
        Err(jam_tags::fileinfo::WriteError::ReadOnly)
    ));
    assert_eq!(fi.tags.title, "Titel aus DIIN");
    assert_eq!(fi.format.as_deref(), Some("DSDIFF (DSD64)"));
    // ID3 im DSDIFF hat Vorrang vor DIIN
    let dff2 = dir.path("b.dff");
    write_dff(&dff2, &bits, "DIIN", &id3("ID3-Titel", "X"), false);
    assert_eq!(
        jam_tags::fileinfo::read(&dff2).unwrap().tags.title,
        "ID3-Titel"
    );
    // DST ohne Rahmen: Info ja, Wiedergabe mit Fehler (DST selbst: `dst_decodes_like_uncompressed`)
    let dst = dir.path("c.dff");
    write_dff(&dst, &bits, "DST", &[], true);
    let fi = jam_tags::fileinfo::read(&dst).unwrap();
    assert_eq!(fi.format.as_deref(), Some("DSDIFF (DSD64, DST)"));
    assert!((fi.duration.unwrap().as_secs_f64() - 1.0).abs() < 1e-6);
    assert!(matches!(
        FileDecoder::open(&dst, TrackId(0)),
        Err(AudioError::Decode(_))
    ));
    // beschädigt: abgeschnitten, Unsinn → Fehler oder kürzer, keine Panik
    let raw = std::fs::read(&dsf).unwrap();
    for cut in [10, 60, 92, 5000] {
        let p = dir.path("cut.dsf");
        std::fs::write(&p, &raw[..cut]).unwrap();
        if let Ok((mut d, _)) = FileDecoder::open(&p, TrackId(0)) {
            let mut v = Vec::new();
            while let Ok(true) = d.decode_next(&mut v) {}
        }
    }
}

/// Alle vier Formate: Ton der Note (Sample mit 32 Werten je Periode bei 8363 Hz → 261,3 Hz;
/// beim MOD je nach Amiga-Takt 259–261 Hz), Dauer 16 Zeilen = 1,92 s (Zeitleiste und Ausgabe),
/// Titel und Instrumentenname, Spulen auf Zeilenanfang.
#[test]
fn tracker_modules_play() {
    let dir = TempDir::new("mod");
    let files = [
        (
            "a.mod",
            build_mod(false),
            "Testmodul",
            "Sinus-Sample",
            "MOD",
        ),
        ("a.s3m", build_s3m(), "S3M-Modul", "S3M-Sinu", "S3M"),
        ("a.xm", build_xm(), "XM-Modul", "XM-Sinus", "XM"),
        ("a.it", build_it(), "IT-Modul", "IT-Sinus", "IT"),
    ];
    for (name, bytes, title, instr, fmt) in files {
        let p = dir.path(name);
        std::fs::write(&p, bytes).unwrap();
        let fi = jam_tags::fileinfo::read(&p).unwrap();
        assert!(
            fi.format.as_deref().unwrap().contains(fmt),
            "{name}: {:?}",
            fi.format
        );
        assert_eq!(fi.tags.title, title, "{name}");
        assert!(
            fi.tags.comment.contains(instr),
            "{name}: {:?}",
            fi.tags.comment
        );
        let secs = ROWS as f64 * ROW_SECS;
        let d = fi.duration.unwrap().as_secs_f64();
        assert!((d - secs).abs() < 1e-6, "{name}: Dauer {d}");
        let (_, info) = FileDecoder::open(&p, TrackId(0)).unwrap();
        assert_eq!(info.title.as_deref(), Some(title));
        let a = decode(&p);
        assert_eq!((a.rate, a.ch), (44_100, 2));
        let len = a.frames() as f64 / 44_100.0;
        assert!(
            (len - secs).abs() <= ROW_SECS,
            "{name}: Länge {len} statt {secs}"
        );
        let x: Vec<f32> = (0..a.frames())
            .map(|i| a.data[2 * i] + a.data[2 * i + 1])
            .collect();
        let tone = &x[(0.2 * 44_100.0) as usize..(1.6 * 44_100.0) as usize];
        let f = freq(tone, 44_100);
        assert!((258.0..263.0).contains(&f), "{name}: {f} Hz");
        assert!(amp(tone) > 0.05, "{name}: zu leise {}", amp(tone));
        // Spulen: auf Zeilenanfang, danach weiter Ton
        let (mut dec, _) = FileDecoder::open(&p, TrackId(0)).unwrap();
        let got = dec.seek_frame((1.0 * 44_100.0) as u64).unwrap();
        let row = (ROW_SECS * 44_100.0) as u64;
        assert!(
            got <= 44_100 && got + row + 1 >= 44_100,
            "{name}: Spulen auf {got}"
        );
        let mut v = Vec::new();
        while v.len() < 8192 && dec.decode_next(&mut v).unwrap() {}
        assert!(!v.is_empty(), "{name}: nach dem Spulen nichts");
    }
    // Endlosschleife (B00): Dauer = ein Durchlauf (16 + 4 Zeilen), Ausgabe endet
    let p = dir.path("loop.mod");
    std::fs::write(&p, build_mod(true)).unwrap();
    let secs = 20.0 * ROW_SECS;
    let d = jam_tags::fileinfo::read(&p)
        .unwrap()
        .duration
        .unwrap()
        .as_secs_f64();
    assert!((d - secs).abs() < 1e-6, "Schleife: Dauer {d}");
    let a = decode(&p);
    let len = a.frames() as f64 / 44_100.0;
    assert!((len - secs).abs() <= ROW_SECS, "Schleife: Länge {len}");
    // beschädigt: abgeschnitten → Fehler oder Ausgabe, keine Panik
    let raw = build_xm();
    for cut in [17, 80, 340, 400] {
        let p = dir.path("cut.xm");
        std::fs::write(&p, &raw[..cut]).unwrap();
        let _ = jam_tags::fileinfo::read(&p);
        if let Ok((mut d, _)) = FileDecoder::open(&p, TrackId(0)) {
            let mut v = Vec::new();
            while let Ok(true) = d.decode_next(&mut v) {}
        }
    }
}

/// MIDI mit der Mini-SoundFont: ohne SoundFont klare Meldung; Länge exakt 3,0 s; Stille vor
/// der Note; 440 Hz bzw. 880 Hz; Pegel steigt mit dem Anschlag; nach Note aus still; Spulen.
#[test]
fn midi_with_soundfont() {
    let _g = OPTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let dir = TempDir::new("midi");
    let mid = dir.path("a.mid");
    std::fs::write(&mid, build_mid(100)).unwrap();
    let quiet = dir.path("b.kar");
    std::fs::write(&quiet, build_mid(40)).unwrap();
    let sf2 = dir.path("mini.sf2");
    std::fs::write(&sf2, build_sf2()).unwrap();
    set_options(FormatOptions::default());
    // ohne gewählte SoundFont: automatisch aus /usr/share/sounds/sf2 (F6c), sonst Meldung
    if jam_audio::formats::effective_soundfont().is_none() {
        match FileDecoder::open(&mid, TrackId(0)) {
            Err(AudioError::Unsupported(m)) => assert!(m.contains("SoundFont"), "{m}"),
            Err(e) => panic!("falscher Fehler: {e}"),
            Ok(_) => panic!("ohne SoundFont geöffnet"),
        }
    }
    // Dateiinfo geht ohne SoundFont
    let fi = jam_tags::fileinfo::read(&mid).unwrap();
    assert_eq!(fi.tags.title, "Test");
    assert!((fi.duration.unwrap().as_secs_f64() - 3.0).abs() < 1e-9);
    assert_eq!(fi.format.as_deref(), Some("MIDI (Format 0)"));
    set_options(FormatOptions {
        soundfont: Some(sf2.clone()),
        ..FormatOptions::default()
    });
    let a = decode(&mid);
    assert_eq!((a.rate, a.ch), (44_100, 2));
    assert_eq!(a.frames(), 3 * 44_100);
    let l = |from: f64, to: f64| a.channel(0, from, to);
    assert!(
        peak(&l(0.0, 0.49)) < 1e-4,
        "vor der Note: {}",
        peak(&l(0.0, 0.49))
    );
    let f = freq(&l(0.7, 1.4), 44_100);
    assert!((f / 440.0 - 1.0).abs() < 2e-3, "A4: {f} Hz");
    let f = freq(&l(2.1, 2.4), 44_100);
    assert!((f / 880.0 - 1.0).abs() < 2e-3, "A5: {f} Hz");
    let loud = amp(&l(0.7, 1.4));
    assert!(loud > 0.01, "Pegel {loud}");
    assert!(
        peak(&l(1.8, 1.99)) < 1e-3,
        "nach Note aus: {}",
        peak(&l(1.8, 1.99))
    );
    let b = decode(&quiet);
    let soft = amp(&b.channel(0, 0.7, 1.4));
    assert!(soft < loud * 0.7, "Anschlag 40: {soft} gegen {loud}");
    // Spulen: genau auf das Ziel; vor der zweiten Note gesprungen klingt sie wie ohne Sprung
    let (mut d, info) = FileDecoder::open(&mid, TrackId(0)).unwrap();
    assert_eq!(info.title.as_deref(), Some("Test"));
    let target = (1.8 * 44_100.0) as u64;
    assert_eq!(d.seek_frame(target).unwrap(), target);
    let mut v = Vec::new();
    while d.decode_next(&mut v).unwrap() {}
    assert_eq!(v.len() / 2, a.frames() - target as usize);
    let tail: Vec<f32> = v.iter().step_by(2).copied().collect();
    let from = ((2.1 - 1.8) * 44_100.0) as usize;
    let f = freq(&tail[from..from + 13_000], 44_100);
    assert!((f / 880.0 - 1.0).abs() < 2e-3, "nach dem Spulen: {f} Hz");
    // keine MIDI-Datei mit MIDI-Kennung → Fehler, keine Panik
    let bad = dir.path("bad.mid");
    std::fs::write(
        &bad,
        b"MThd\0\0\0\x06\0\0\0\x01\x01\xe0MTrk\0\0\0\x04\0\x90",
    )
    .unwrap();
    assert!(FileDecoder::open(&bad, TrackId(0)).is_err());
    set_options(FormatOptions::default());
}

/// Attrappe eines DoP-fähigen Geräts: nimmt nur 176,4 kHz Stereo an, sammelt die Samples.
struct MockDop {
    got: Vec<i32>,
    format: Option<jam_audio::dop::DopFormat>,
}

impl jam_audio::dop::DopSink for MockDop {
    fn caps(&self, rate: u32, channels: u16) -> jam_audio::dop::DeviceCaps {
        jam_audio::dop::DeviceCaps {
            rate_ok: rate == 176_400 && channels == 2,
            format: self.format,
        }
    }
    fn write(&mut self, samples: &[i32]) -> Result<(), AudioError> {
        self.got.extend_from_slice(samples);
        Ok(())
    }
}

/// DoP (H5, Rückfrage 447): DSF (LSB zuerst) und DSDIFF (MSB zuerst), Länge kein Vielfaches
/// von 16 Bit – an der Attrappe kommen die DSD-Bits Bit für Bit wieder an, die Kennungen
/// wechseln 0x05/0xFA; S32 und S24; Spulen setzt die Kennungsfolge fort; Bedingungen
/// (Lautstärke, Gerät) über `check`.
#[test]
fn dsd_as_dop_is_bit_exact() {
    use jam_audio::dop::{self, Conditions, DopFormat, DopReader, DopSink};
    let dir = TempDir::new("dop");
    // Zufallsbits (Xorshift), 2 Kanäle, 100 003 Bits je Kanal
    let mut x = 0x9E37_79B9u32;
    let n = 100_003;
    let bits: Vec<Vec<bool>> = (0..2)
        .map(|_| {
            (0..n)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    x & 1 == 1
                })
                .collect()
        })
        .collect();
    let dsf = dir.path("r.dsf");
    write_dsf(&dsf, &bits, &[]);
    let dff = dir.path("r.dff");
    write_dff(&dff, &bits, "", &[], false);
    for p in [&dsf, &dff] {
        for format in [DopFormat::S32, DopFormat::S24] {
            let dsd = jam_audio::dsd::Dsd::open(p, DsdRate::X2).unwrap();
            let mut r = DopReader::new(dsd, format);
            let mut sink = MockDop {
                got: Vec::new(),
                format: Some(format),
            };
            let c = Conditions {
                enabled: true,
                volume: 1.0,
                dsp_off: dop::dsp_off(&jam_dsp::DspSettings::default()),
                mixing_off: dop::mixing_off(&jam_core::PlaybackSettings::EXACT),
                device: sink.caps(r.rate(), r.channels()),
            };
            assert_eq!(dop::check(&c), Ok(format));
            assert_eq!(
                dop::check(&Conditions { volume: 0.5, ..c }),
                Err(dop::Refusal::Volume)
            );
            let frames = dop::play(&mut r, &mut sink).unwrap();
            assert_eq!(frames, (n as u64).div_ceil(16), "{}", p.display());
            assert_eq!(sink.got.len() as u64, frames * 2);
            for (k, frame) in sink.got.chunks(2).enumerate() {
                for (c, &s) in frame.iter().enumerate() {
                    let w = match format {
                        DopFormat::S32 => {
                            assert_eq!(s & 0xff, 0, "S32: unterstes Byte 0");
                            (s as u32) >> 8
                        }
                        DopFormat::S24 => (s as u32) & 0xff_ffff,
                    };
                    let want_marker = if k % 2 == 0 { 0x05 } else { 0xFA };
                    assert_eq!(w >> 16, want_marker, "Frame {k}");
                    for b in 0..16 {
                        let i = k * 16 + b;
                        if i < n {
                            let bit = (w >> (15 - b)) & 1 == 1;
                            assert_eq!(bit, bits[c][i], "{} Kanal {c} Bit {i}", p.display());
                        }
                    }
                }
            }
            // Spulen: ab Frame 1001 dieselben Samples, Kennung ungerade
            assert_eq!(r.seek(1001), 1001);
            let mut out = Vec::new();
            r.next(&mut out).unwrap();
            assert_eq!(out[..200], sink.got[2002..2202]);
        }
    }
    // Gerät ohne passendes Format: PCM wie bisher
    let sink = MockDop {
        got: Vec::new(),
        format: None,
    };
    let dsd = jam_audio::dsd::Dsd::open(&dsf, DsdRate::X2).unwrap();
    let r = DopReader::new(dsd, DopFormat::S32);
    let c = Conditions {
        enabled: true,
        volume: 1.0,
        dsp_off: true,
        mixing_off: true,
        device: sink.caps(r.rate(), r.channels()),
    };
    assert_eq!(dop::check(&c), Err(dop::Refusal::Device));
}

/// DoP durch die Wiedergabe-Engine (H5): Offline-Ausgabe als Attrappe eines Geräts mit 32 Bit
/// Ganzzahl (Wandlung wie cpal: × 2³¹). Mit allen Bedingungen kommen die Wörter des
/// `DopReader` Bit für Bit an; mit Lautstärke < 100 % oder ohne Einstellung wird wie bisher
/// nach PCM gewandelt (keine Kennungen).
#[test]
fn dop_through_engine_is_bit_exact() {
    use jam_audio::dop::{DopFormat, DopReader};
    let _g = OPTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let dir = TempDir::new("dopeng");
    let bits = dsd_bits(0.3);
    let dsf = dir.path("t.dsf");
    write_dsf(&dsf, &bits, &[]);
    let mut want = Vec::new();
    let mut r = DopReader::new(
        jam_audio::dsd::Dsd::open(&dsf, DsdRate::X2).unwrap(),
        DopFormat::S32,
    );
    while r.next(&mut want).unwrap() {}
    let render = |dop: bool, volume: f32| -> Vec<i32> {
        set_options(FormatOptions {
            dsd_dop: dop,
            ..FormatOptions::default()
        });
        let spec = jam_core::AudioSpec::new(176_400, 2);
        let (player, mut pipe) = jam_audio::Player::offline(spec);
        player.set_dop_output(Some(DopFormat::S32));
        player.set_playback(jam_core::PlaybackSettings::EXACT);
        player.set_volume(volume);
        player.sync();
        player.load([dsf.clone()]);
        let mut out = Vec::new();
        jam_audio::render_until_finished(
            &player,
            &mut pipe,
            std::time::Duration::from_secs(30),
            |s| out.extend(s.iter().map(|&x| (f64::from(x) * 2147483648.0) as i32)),
        )
        .unwrap();
        out
    };
    let got = render(true, 1.0);
    set_options(FormatOptions::default());
    assert_eq!(got.len(), want.len(), "Länge");
    let diff = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(diff, None, "DoP: Abweichung ab Sample {diff:?}");
    let has_markers = |v: &[i32]| {
        v.chunks(2)
            .take(1000)
            .enumerate()
            .all(|(k, f)| (f[0] as u32 >> 24) as u8 == if k % 2 == 0 { 0x05 } else { 0xFA })
    };
    assert!(has_markers(&got));
    for (dop, vol) in [(true, 0.5), (false, 1.0)] {
        let pcm = render(dop, vol);
        set_options(FormatOptions::default());
        assert!(!has_markers(&pcm), "PCM erwartet bei {dop}/{vol}");
    }
}

mod dst_enc;

/// DSDIFF mit `DST `-Chunk aus fertigen Rahmen (`FRTE`: Anzahl, 75 je Sekunde).
fn write_dff_dst(path: &Path, channels: usize, frames: &[Vec<u8>]) {
    let mut prop = b"SND ".to_vec();
    prop.extend(chunk(b"FS  ", &DSD64.to_be_bytes()));
    let mut chnl = (channels as u16).to_be_bytes().to_vec();
    chnl.extend_from_slice(b"SLFTSRGT");
    prop.extend(chunk(b"CHNL", &chnl));
    prop.extend(chunk(b"CMPR", b"DST \x03DST\0"));
    let mut body = b"DSD ".to_vec();
    body.extend(chunk(b"FVER", &0x0105_0000u32.to_be_bytes()));
    body.extend(chunk(b"PROP", &prop));
    let mut frte = (frames.len() as u32).to_be_bytes().to_vec();
    frte.extend_from_slice(&75u16.to_be_bytes());
    let mut dst = chunk(b"FRTE", &frte);
    for f in frames {
        dst.extend(chunk(b"DSTF", f));
    }
    body.extend(chunk(b"DST ", &dst));
    std::fs::write(path, chunk(b"FRM8", &body)).unwrap();
}

/// Eigene DSD-Bits als DST-Rahmen: kodiert (Test-Kodierer aus `dsd-dst`) und der letzte Rahmen
/// unkomprimiert abgelegt.
fn dst_case(dir: &TempDir) -> (PathBuf, PathBuf) {
    let per_frame = (DSD64 / 75) as usize; // Bits je Kanal und Rahmen
    let n_frames = 12;
    let mut bits = dsd_bits(1.0);
    for b in &mut bits {
        b.truncate(per_frame * n_frames);
    }
    let plain = dir.path("plain.dff");
    write_dff(&plain, &bits, "", &[], false);
    let packed: Vec<Vec<u8>> = bits.iter().map(|c| pack(c, false)).collect();
    let bpf = per_frame / 8;
    let frames: Vec<Vec<u8>> = (0..n_frames)
        .map(|k| {
            let mut inter = Vec::with_capacity(bpf * 2);
            for q in k * bpf..(k + 1) * bpf {
                for p in &packed {
                    inter.push(p[q]);
                }
            }
            if k == n_frames - 1 {
                let mut f = vec![0u8];
                f.extend(inter);
                f
            } else {
                dst_enc::encode(&inter, 2, &dst_enc::Setup::simple(2))
            }
        })
        .collect();
    let dst = dir.path("dst.dff");
    write_dff_dst(&dst, 2, &frames);
    (plain, dst)
}

/// DST (H5, Rückfrage 448): kodierte und unkomprimierte Rahmen ergeben dieselben Samples wie
/// die unkomprimierte Datei mit denselben Bits – als PCM, beim Spulen (auch mitten in einen
/// Rahmen) und als DoP; beschädigte Rahmen: Fehler, keine Panik.
#[test]
fn dst_decodes_like_uncompressed() {
    let _g = OPTIONS.lock().unwrap_or_else(|e| e.into_inner());
    set_options(FormatOptions::default());
    let dir = TempDir::new("dst");
    let (plain, dst) = dst_case(&dir);
    let want = decode(&plain);
    let got = decode(&dst);
    assert_eq!(got.data.len(), want.data.len(), "Länge");
    assert!(
        got.data == want.data,
        "DST: andere Samples als unkomprimiert"
    );
    check_seek(&dst, &want, &[0, 1, 1175, 1176, 5000, 9000]);
    for (p, q) in [(&plain, &dst)] {
        let mut a = Vec::new();
        let mut b = Vec::new();
        let mut ra = jam_audio::dop::DopReader::new(
            jam_audio::dsd::Dsd::open(p, DsdRate::X2).unwrap(),
            jam_audio::dop::DopFormat::S32,
        );
        let mut rb = jam_audio::dop::DopReader::new(
            jam_audio::dsd::Dsd::open(q, DsdRate::X2).unwrap(),
            jam_audio::dop::DopFormat::S32,
        );
        while ra.next(&mut a).unwrap() {}
        while rb.next(&mut b).unwrap() {}
        assert!(a == b, "DoP aus DST");
    }
    // beschädigt: Rahmen verfälscht bzw. Datei abgeschnitten
    let raw = std::fs::read(&dst).unwrap();
    for (i, cut) in [(0usize, raw.len() / 2), (1, raw.len())] {
        let mut bad = raw[..cut].to_vec();
        if i == 1 {
            for b in bad.iter_mut().skip(300).step_by(97) {
                *b ^= 0x5a;
            }
        }
        let p = dir.path("bad.dff");
        std::fs::write(&p, &bad).unwrap();
        if let Ok((mut d, _)) = FileDecoder::open(&p, TrackId(0)) {
            let mut out = Vec::new();
            while let Ok(true) = d.decode_next(&mut out) {}
        }
    }
}

/// DST gegen `ffmpeg` (eigener DST-Dekoder, unabhängig von `dsd-dst`): `ffmpeg` macht aus der
/// DST-Datei und der unkomprimierten Datei mit denselben Bits dasselbe PCM – damit sind die
/// Testrahmen gültiges DST, nicht nur für `dsd-dst` lesbar.
#[test]
#[ignore = "benötigt ffmpeg: make test-formats"]
fn dst_frames_are_valid_for_ffmpeg() {
    let dir = TempDir::new("dstff");
    let (plain, dst) = dst_case(&dir);
    let pcm = |p: &Path| -> Vec<u8> {
        let out = p.with_extension("raw");
        let st = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
            .arg(p)
            .args(["-f", "f32le"])
            .arg(&out)
            .status()
            .expect("ffmpeg nicht ausführbar – siehe Containerfile");
        assert!(st.success(), "ffmpeg {}", p.display());
        std::fs::read(&out).unwrap()
    };
    let a = pcm(&plain);
    let b = pcm(&dst);
    assert!(!a.is_empty());
    assert_eq!(a.len(), b.len());
    // die kodierten Rahmen (alle außer dem letzten): bitgleich. Im letzten Rahmen weicht
    // `ffmpeg` bei der *unkomprimierten* Datei ab (Ende des Datenblocks als Stille gemessen),
    // nicht bei DST – deshalb dort nicht verglichen.
    let coded = a.len() / 12 * 11;
    assert!(a[..coded] == b[..coded], "ffmpeg: DST ≠ unkomprimiert");
}
