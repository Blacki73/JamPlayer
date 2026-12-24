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
    // DST: Info ja, Wiedergabe nein
    let dst = dir.path("c.dff");
    write_dff(&dst, &bits, "DST", &[], true);
    let fi = jam_tags::fileinfo::read(&dst).unwrap();
    assert_eq!(fi.format.as_deref(), Some("DSDIFF (DSD64, DST)"));
    assert!((fi.duration.unwrap().as_secs_f64() - 1.0).abs() < 1e-6);
    assert!(matches!(
        FileDecoder::open(&dst, TrackId(0)),
        Err(AudioError::Unsupported(_))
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
