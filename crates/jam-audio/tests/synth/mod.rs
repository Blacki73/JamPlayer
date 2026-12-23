//! Erzeuger synthetischer Testdateien (F4, ab F5 gemeinsam genutzt): DSD (DSF/DSDIFF) aus
//! einem eigenen Sigma-Delta-Modulator, Tracker-Module (MOD/S3M/XM/IT) mit einem
//! Sinus-Sample, Mini-SoundFont (SF2) und MIDI-Dateien. Eingebunden von
//! `tests/dsd_tracker_midi.rs` und `jam-convert/tests/convert.rs` (über `#[path]`).
#![allow(dead_code)]

use std::path::Path;

// ---------------------------------------------------------------- DSD

pub const DSD64: u32 = 2_822_400;

/// Sigma-Delta-Modulator 2. Ordnung; Ausgabe je Sample ein Bit (1 = +1).
pub fn sdm(x: impl Iterator<Item = f64>) -> Vec<bool> {
    let (mut i1, mut i2, mut y) = (0.0f64, 0.0f64, 0.0f64);
    x.map(|v| {
        i1 += v - y;
        i2 += i1 - y;
        let bit = i2 >= 0.0;
        y = if bit { 1.0 } else { -1.0 };
        bit
    })
    .collect()
}

/// Testsignal je Kanal: 0,2 s Stille, dann Sinus (Amplitude 0,5 = 50 % Modulation).
pub const DSD_FREQ: [f64; 2] = [1000.0, 3000.0];
pub const DSD_SILENCE: f64 = 0.2;

pub fn dsd_bits(secs: f64) -> Vec<Vec<bool>> {
    let n = (secs * f64::from(DSD64)) as usize;
    DSD_FREQ
        .iter()
        .map(|&f| {
            sdm((0..n).map(move |i| {
                let t = i as f64 / f64::from(DSD64);
                if t < DSD_SILENCE {
                    0.0
                } else {
                    0.5 * (std::f64::consts::TAU * f * t).sin()
                }
            }))
        })
        .collect()
}

/// Bits zu Bytes (MSB zuerst oder LSB zuerst), Rest mit Ruhemuster aufgefüllt.
pub fn pack(bits: &[bool], lsb_first: bool) -> Vec<u8> {
    bits.chunks(8)
        .map(|c| {
            let mut b = 0u8;
            for (i, &v) in c.iter().enumerate() {
                if v {
                    b |= if lsb_first { 1 << i } else { 0x80 >> i };
                }
            }
            if c.len() < 8 {
                // Ruhemuster für die fehlenden Bits
                let idle = if lsb_first { 0x96u8 } else { 0x69 };
                let mask = if lsb_first {
                    0xffu8 << c.len()
                } else {
                    0xffu8 >> c.len()
                };
                b |= idle & mask;
            }
            b
        })
        .collect()
}

pub fn id3(title: &str, artist: &str) -> Vec<u8> {
    use lofty::config::WriteOptions;
    use lofty::id3::v2::Id3v2Tag;
    use lofty::tag::{Accessor, TagExt};
    let mut t = Id3v2Tag::default();
    t.set_title(title.into());
    t.set_artist(artist.into());
    let mut b = Vec::new();
    t.dump_to(&mut b, WriteOptions::default()).unwrap();
    b
}

pub fn write_dsf(path: &Path, ch: &[Vec<bool>], tag: &[u8]) {
    let frames = ch[0].len() as u64;
    let block = 4096usize;
    let packed: Vec<Vec<u8>> = ch.iter().map(|c| pack(c, true)).collect();
    let blocks = packed[0].len().div_ceil(block);
    let mut data = Vec::new();
    for g in 0..blocks {
        for p in &packed {
            let s = &p[(g * block).min(p.len())..((g + 1) * block).min(p.len())];
            data.extend_from_slice(s);
            data.resize(data.len() + block - s.len(), 0); // Auffüllung des letzten Blocks
        }
    }
    let meta = if tag.is_empty() {
        0
    } else {
        92 + data.len() as u64
    };
    let total = 92 + data.len() as u64 + tag.len() as u64;
    let mut v = Vec::new();
    v.extend_from_slice(b"DSD ");
    v.extend_from_slice(&28u64.to_le_bytes());
    v.extend_from_slice(&total.to_le_bytes());
    v.extend_from_slice(&meta.to_le_bytes());
    v.extend_from_slice(b"fmt ");
    v.extend_from_slice(&52u64.to_le_bytes());
    let kind = if ch.len() == 2 { 2 } else { 1 };
    for x in [1u32, 0, kind, ch.len() as u32, DSD64, 1] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v.extend_from_slice(&frames.to_le_bytes());
    v.extend_from_slice(&(block as u32).to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(12 + data.len() as u64).to_le_bytes());
    v.extend_from_slice(&data);
    v.extend_from_slice(tag);
    std::fs::write(path, v).unwrap();
}

pub fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(body.len() as u64).to_be_bytes());
    v.extend_from_slice(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

pub fn write_dff(path: &Path, ch: &[Vec<bool>], title: &str, tag: &[u8], dst: bool) {
    let packed: Vec<Vec<u8>> = ch.iter().map(|c| pack(c, false)).collect();
    let mut data = Vec::new();
    for k in 0..packed[0].len() {
        for p in &packed {
            data.push(p[k]);
        }
    }
    let mut prop = b"SND ".to_vec();
    prop.extend(chunk(b"FS  ", &DSD64.to_be_bytes()));
    let mut chnl = (ch.len() as u16).to_be_bytes().to_vec();
    chnl.extend_from_slice(b"SLFTSRGT");
    prop.extend(chunk(b"CHNL", &chnl));
    let cmpr = if dst {
        b"DST \x03DST\0".to_vec()
    } else {
        b"DSD \x0enot compressed\0".to_vec()
    };
    prop.extend(chunk(b"CMPR", &cmpr));
    let mut body = b"DSD ".to_vec();
    body.extend(chunk(b"FVER", &0x0105_0000u32.to_be_bytes()));
    body.extend(chunk(b"PROP", &prop));
    if dst {
        let mut frte = 75u32.to_be_bytes().to_vec(); // 75 Rahmen = 1 s
        frte.extend_from_slice(&75u16.to_be_bytes());
        body.extend(chunk(b"DST ", &chunk(b"FRTE", &frte)));
    } else {
        body.extend(chunk(b"DSD ", &data));
    }
    let mut diti = (title.len() as u32).to_be_bytes().to_vec();
    diti.extend_from_slice(title.as_bytes());
    body.extend(chunk(b"DIIN", &chunk(b"DITI", &diti)));
    if !tag.is_empty() {
        body.extend(chunk(b"ID3 ", tag));
    }
    std::fs::write(path, chunk(b"FRM8", &body)).unwrap();
}

// ---------------------------------------------------------------- Tracker-Module

/// Sinus mit 32 Samples je Periode, 8 Bit vorzeichenbehaftet.
pub fn sine8(periods: usize) -> Vec<i8> {
    (0..32 * periods)
        .map(|i| ((std::f64::consts::TAU * i as f64 / 32.0).sin() * 100.0).round() as i8)
        .collect()
}

/// Zeilen eines Musters bis zum Musterabbruch bzw. Sprung.
pub const ROWS: usize = 16;
/// Dauer einer Zeile bei Tempo 6 und 125 BPM: 6 × 2,5 / 125 s.
pub const ROW_SECS: f64 = 0.12;

/// ProTracker-MOD (M.K., 4 Kanäle): Note C-2 (Periode 428) mit Sample 1 in Zeile 0,
/// Musterabbruch (D00) in Zeile 15. `jump`: zweites Muster, das nach 4 Zeilen zur
/// Position 0 zurückspringt (B00) – das Lied wiederholt sich endlos.
pub fn build_mod(jump: bool) -> Vec<u8> {
    let s = sine8(64);
    let mut v = Vec::new();
    let mut title = b"Testmodul".to_vec();
    title.resize(20, 0);
    v.extend_from_slice(&title);
    for k in 0..31 {
        let mut name = if k == 0 {
            b"Sinus-Sample".to_vec()
        } else {
            Vec::new()
        };
        name.resize(22, 0);
        v.extend_from_slice(&name);
        let words = if k == 0 { (s.len() / 2) as u16 } else { 0 };
        v.extend_from_slice(&words.to_be_bytes());
        v.push(0); // Feinstimmung
        v.push(if k == 0 { 64 } else { 0 });
        v.extend_from_slice(&0u16.to_be_bytes()); // Schleifenanfang
        v.extend_from_slice(&(if k == 0 { words } else { 1 }).to_be_bytes());
    }
    let orders = if jump { 2 } else { 1 };
    v.push(orders);
    v.push(127);
    let mut table = [0u8; 128];
    table[1] = 1;
    v.extend_from_slice(&table);
    v.extend_from_slice(b"M.K.");
    let cell = |period: u16, sample: u8, fx: u8, param: u8| -> [u8; 4] {
        [
            (sample & 0xf0) | (period >> 8) as u8,
            period as u8,
            ((sample & 0x0f) << 4) | fx,
            param,
        ]
    };
    for pat in 0..orders {
        for row in 0..64 {
            for c in 0..4 {
                let x = match (pat, row, c) {
                    (0, 0, 0) => cell(428, 1, 0, 0),
                    (0, 15, 1) => cell(0, 0, 0xd, 0),
                    (1, 3, 1) => cell(0, 0, 0xb, 0),
                    _ => [0; 4],
                };
                v.extend_from_slice(&x);
            }
        }
    }
    v.extend(s.iter().map(|&b| b as u8));
    v
}

/// Scream Tracker 3 (S3M): Note C-4 mit Instrument 1 (C2Spd 8363), Musterabbruch in Zeile 15.
pub fn build_s3m() -> Vec<u8> {
    let s = sine8(64);
    let mut v = vec![0u8; 96];
    v[..10].copy_from_slice(b"S3M-Modul\0");
    v[28] = 0x1a;
    v[29] = 16;
    v[32..34].copy_from_slice(&2u16.to_le_bytes()); // Positionen (0, Ende)
    v[34..36].copy_from_slice(&1u16.to_le_bytes());
    v[36..38].copy_from_slice(&1u16.to_le_bytes());
    v[40..42].copy_from_slice(&0x1320u16.to_le_bytes());
    v[42..44].copy_from_slice(&1u16.to_le_bytes()); // Samples mit Vorzeichen
    v[44..48].copy_from_slice(b"SCRM");
    v[48] = 64;
    v[49] = 6;
    v[50] = 125;
    v[51] = 0x80 | 48;
    for c in 0..32 {
        v[64 + c] = if c < 4 { c as u8 } else { 255 };
    }
    v.extend_from_slice(&[0, 255]); // Positionen
                                    // Parapointer: Instrument bei 112, Muster bei 192, Sample bei 512
    v.extend_from_slice(&7u16.to_le_bytes());
    v.extend_from_slice(&12u16.to_le_bytes());
    v.resize(112, 0);
    let mut ins = vec![0u8; 80];
    ins[0] = 1;
    ins[1..9].copy_from_slice(b"SINE.SMP");
    ins[14..16].copy_from_slice(&32u16.to_le_bytes()); // 512 / 16
    ins[16..20].copy_from_slice(&(s.len() as u32).to_le_bytes());
    ins[24..28].copy_from_slice(&(s.len() as u32).to_le_bytes());
    ins[28] = 64;
    ins[31] = 1; // Schleife
    ins[32..36].copy_from_slice(&8363u32.to_le_bytes());
    ins[48..56].copy_from_slice(b"S3M-Sinu");
    ins[76..80].copy_from_slice(b"SCRS");
    v.extend_from_slice(&ins);
    v.resize(192, 0);
    let mut pat = Vec::new();
    for row in 0..64 {
        if row == 0 {
            pat.extend_from_slice(&[0x20 | 0x40, 0x40, 1, 64]); // Kanal 0: C-4, Instr. 1, Vol 64
        }
        if row == 15 {
            pat.extend_from_slice(&[0x80 | 1, 3, 0]); // Kanal 1: C00 (Musterabbruch)
        }
        pat.push(0);
    }
    v.extend_from_slice(&((pat.len() + 2) as u16).to_le_bytes());
    v.extend_from_slice(&pat);
    v.resize(512, 0);
    v.extend(s.iter().map(|&b| b as u8));
    v
}

/// FastTracker 2 (XM, 2 Kanäle, lineare Frequenzen): Note C-4 (49) mit Instrument 1,
/// Musterabbruch (D00) in Zeile 15.
pub fn build_xm() -> Vec<u8> {
    let s = sine8(64);
    let mut v = b"Extended Module: ".to_vec();
    let mut name = b"XM-Modul".to_vec();
    name.resize(20, 0);
    v.extend_from_slice(&name);
    v.push(0x1a);
    let mut tracker = b"JamPlayer-Test".to_vec();
    tracker.resize(20, 0);
    v.extend_from_slice(&tracker);
    v.extend_from_slice(&0x0104u16.to_le_bytes());
    v.extend_from_slice(&276u32.to_le_bytes());
    for x in [1u16, 0, 2, 1, 1, 1, 6, 125] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v.extend_from_slice(&[0u8; 256]);
    // Muster: 16 Zeilen ungepackt (je Kanal 5 Bytes)
    let mut data = Vec::new();
    for row in 0..ROWS {
        let c0 = if row == 0 { [49, 1, 0, 0, 0] } else { [0; 5] };
        let c1 = if row == ROWS - 1 {
            [0, 0, 0, 0xd, 0]
        } else {
            [0; 5]
        };
        data.extend_from_slice(&c0);
        data.extend_from_slice(&c1);
    }
    v.extend_from_slice(&9u32.to_le_bytes());
    v.push(0);
    v.extend_from_slice(&(ROWS as u16).to_le_bytes());
    v.extend_from_slice(&(data.len() as u16).to_le_bytes());
    v.extend_from_slice(&data);
    // Instrument mit einem Sample
    let mut ins = vec![0u8; 263];
    ins[0..4].copy_from_slice(&263u32.to_le_bytes());
    ins[4..13].copy_from_slice(b"XM-Sinus\0");
    ins[27..29].copy_from_slice(&1u16.to_le_bytes());
    ins[29..33].copy_from_slice(&40u32.to_le_bytes());
    v.extend_from_slice(&ins);
    let mut sh = vec![0u8; 40];
    sh[0..4].copy_from_slice(&(s.len() as u32).to_le_bytes());
    sh[8..12].copy_from_slice(&(s.len() as u32).to_le_bytes());
    sh[12] = 64;
    sh[14] = 1; // Vorwärtsschleife, 8 Bit
    sh[15] = 128;
    v.extend_from_slice(&sh);
    // Delta-kodiert
    let mut old = 0i8;
    for &x in &s {
        v.push(x.wrapping_sub(old) as u8);
        old = x;
    }
    v
}

/// Impulse Tracker (IT, Sample-Modus): Note C-5 (60) mit Sample 1 (C5Speed 8363),
/// Musterabbruch (C00) in Zeile 15.
pub fn build_it() -> Vec<u8> {
    let s = sine8(64);
    let mut v = vec![0u8; 192];
    v[0..4].copy_from_slice(b"IMPM");
    v[4..13].copy_from_slice(b"IT-Modul\0");
    v[32..34].copy_from_slice(&2u16.to_le_bytes()); // Positionen
    v[34..36].copy_from_slice(&0u16.to_le_bytes()); // Instrumente
    v[36..38].copy_from_slice(&1u16.to_le_bytes()); // Samples
    v[38..40].copy_from_slice(&1u16.to_le_bytes()); // Muster
    v[40..42].copy_from_slice(&0x0214u16.to_le_bytes());
    v[42..44].copy_from_slice(&0x0214u16.to_le_bytes());
    v[44..46].copy_from_slice(&1u16.to_le_bytes()); // Stereo
    v[48] = 128;
    v[49] = 48;
    v[50] = 6;
    v[51] = 125;
    v[52] = 128;
    for c in 0..64 {
        v[64 + c] = if c < 4 { 32 } else { 32 | 128 };
        v[128 + c] = 64;
    }
    v.extend_from_slice(&[0, 255]);
    let smp_at = v.len() + 8;
    let pat_at = smp_at + 80;
    v.extend_from_slice(&(smp_at as u32).to_le_bytes());
    v.extend_from_slice(&(pat_at as u32).to_le_bytes());
    let mut sh = vec![0u8; 80];
    sh[0..4].copy_from_slice(b"IMPS");
    sh[17] = 64;
    sh[18] = 1 | 16; // Sample vorhanden, Schleife
    sh[19] = 64;
    sh[20..29].copy_from_slice(b"IT-Sinus\0");
    sh[46] = 1; // mit Vorzeichen
    sh[48..52].copy_from_slice(&(s.len() as u32).to_le_bytes());
    sh[56..60].copy_from_slice(&(s.len() as u32).to_le_bytes());
    sh[60..64].copy_from_slice(&8363u32.to_le_bytes());
    let mut pat = Vec::new();
    for row in 0..64 {
        if row == 0 {
            pat.extend_from_slice(&[1 | 0x80, 1 | 2, 60, 1]); // Kanal 1: Note, Sample
        }
        if row == 15 {
            pat.extend_from_slice(&[2 | 0x80, 8, 3, 0]); // Kanal 2: C00
        }
        pat.push(0);
    }
    let data_at = pat_at + 8 + pat.len();
    sh[72..76].copy_from_slice(&(data_at as u32).to_le_bytes());
    v.extend_from_slice(&sh);
    v.extend_from_slice(&(pat.len() as u16).to_le_bytes());
    v.extend_from_slice(&64u16.to_le_bytes());
    v.extend_from_slice(&[0u8; 4]);
    v.extend_from_slice(&pat);
    v.extend(s.iter().map(|&b| b as u8));
    v
}

// ---------------------------------------------------------------- MIDI

pub fn le16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

pub fn le32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

pub fn riff_chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    le32(&mut v, body.len() as u32);
    v.extend_from_slice(body);
    if body.len() % 2 == 1 {
        v.push(0);
    }
    v
}

pub fn list(kind: &[u8; 4], parts: &[Vec<u8>]) -> Vec<u8> {
    let mut body = kind.to_vec();
    for p in parts {
        body.extend_from_slice(p);
    }
    riff_chunk(b"LIST", &body)
}

pub fn name20(s: &str) -> Vec<u8> {
    let mut v = s.as_bytes().to_vec();
    v.resize(20, 0);
    v
}

/// Mini-SoundFont (SF2 2.01): ein Preset (Bank 0, Programm 0) → ein Instrument → ein
/// Sinus-Sample mit 100 Werten je Periode bei 44 000 Hz (440 Hz), Grundton 69 (A4), Schleife.
pub fn build_sf2() -> Vec<u8> {
    let periods = 20;
    let len = 100 * periods;
    let mut smpl = Vec::new();
    for i in 0..len {
        let x = (std::f64::consts::TAU * i as f64 / 100.0).sin() * 16000.0;
        le16(&mut smpl, x.round() as i16 as u16);
    }
    smpl.resize(smpl.len() + 46 * 2, 0);
    let mut ifil = Vec::new();
    le16(&mut ifil, 2);
    le16(&mut ifil, 1);
    let info = list(
        b"INFO",
        &[
            riff_chunk(b"ifil", &ifil),
            riff_chunk(b"isng", b"EMU8000\0"),
            riff_chunk(b"INAM", b"Mini-Sinus\0\0"),
        ],
    );
    let sdta = list(b"sdta", &[riff_chunk(b"smpl", &smpl)]);
    let mut phdr = Vec::new();
    for (name, bag) in [("Sinus", 0u16), ("EOP", 1)] {
        phdr.extend(name20(name));
        le16(&mut phdr, 0);
        le16(&mut phdr, 0);
        le16(&mut phdr, bag);
        phdr.extend_from_slice(&[0; 12]);
    }
    let bags = |gens: &[u16]| {
        let mut v = Vec::new();
        for &g in gens {
            le16(&mut v, g);
            le16(&mut v, 0);
        }
        v
    };
    let gens = |list: &[(u16, u16)]| {
        let mut v = Vec::new();
        for &(op, amount) in list {
            le16(&mut v, op);
            le16(&mut v, amount);
        }
        v
    };
    let mut inst = Vec::new();
    for (name, bag) in [("Sinus", 0u16), ("EOI", 1)] {
        inst.extend(name20(name));
        le16(&mut inst, bag);
    }
    let mut shdr = Vec::new();
    for (name, end, rate, pitch, kind) in [
        ("Sinus", len as u32, 44_000u32, 69u8, 1u16),
        ("EOS", 0, 0, 0, 0),
    ] {
        shdr.extend(name20(name));
        le32(&mut shdr, 0);
        le32(&mut shdr, end);
        le32(&mut shdr, 0);
        le32(&mut shdr, end);
        le32(&mut shdr, rate);
        shdr.push(pitch);
        shdr.push(0);
        le16(&mut shdr, 0);
        le16(&mut shdr, kind);
    }
    let pdta = list(
        b"pdta",
        &[
            riff_chunk(b"phdr", &phdr),
            riff_chunk(b"pbag", &bags(&[0, 1])),
            riff_chunk(b"pmod", &[0; 10]),
            riff_chunk(b"pgen", &gens(&[(41, 0), (0, 0)])),
            riff_chunk(b"inst", &inst),
            riff_chunk(b"ibag", &bags(&[0, 3])),
            riff_chunk(b"imod", &[0; 10]),
            riff_chunk(b"igen", &gens(&[(58, 69), (54, 1), (53, 0), (0, 0)])),
            riff_chunk(b"shdr", &shdr),
        ],
    );
    let mut body = b"sfbk".to_vec();
    body.extend(info);
    body.extend(sdta);
    body.extend(pdta);
    riff_chunk(b"RIFF", &body)
}

pub fn var(mut v: u32) -> Vec<u8> {
    let mut out = vec![(v & 0x7f) as u8];
    v >>= 7;
    while v > 0 {
        out.insert(0, 0x80 | (v & 0x7f) as u8);
        v >>= 7;
    }
    out
}

/// MIDI Format 0, 480 Ticks je Viertel, 120 BPM: Hall/Chorus aus, Note A4 (69) von 0,5 s bis
/// 1,5 s (Anschlag `vel`), zweite Note A5 (81) von 2,0 s bis 2,5 s, Ende bei 3,0 s.
pub fn build_mid(vel: u8) -> Vec<u8> {
    let mut t = vec![0, 0xff, 0x03, 4];
    t.extend_from_slice(b"Test");
    t.extend_from_slice(&[0, 0xb0, 91, 0, 0, 0xb0, 93, 0]);
    let mut at = 0u32;
    for (tick, msg) in [
        (480u32, [0x90, 69, vel]),
        (1440, [0x80, 69, 0]),
        (1920, [0x90, 81, vel]),
        (2400, [0x80, 81, 0]),
    ] {
        t.extend(var(tick - at));
        t.extend_from_slice(&msg);
        at = tick;
    }
    t.extend(var(2880 - at));
    t.extend_from_slice(&[0xff, 0x2f, 0]);
    let mut b = b"MThd".to_vec();
    b.extend_from_slice(&6u32.to_be_bytes());
    b.extend_from_slice(&0u16.to_be_bytes());
    b.extend_from_slice(&1u16.to_be_bytes());
    b.extend_from_slice(&480u16.to_be_bytes());
    b.extend_from_slice(b"MTrk");
    b.extend_from_slice(&(t.len() as u32).to_be_bytes());
    b.extend_from_slice(&t);
    b
}
