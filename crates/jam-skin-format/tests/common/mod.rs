//! Byte-Builder für synthetische Testdateien (nach docs/spec/**, keine fremden Dateien).
#![allow(dead_code)]

pub fn zlib(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 9)
}

pub fn str16(out: &mut Vec<u8>, s: &str) {
    let u: Vec<u16> = s.encode_utf16().collect();
    out.extend_from_slice(&(u.len() as u16).to_le_bytes());
    for x in u {
        out.extend_from_slice(&x.to_le_bytes());
    }
}

pub fn u32le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// 32-Bit-BMP, unten beginnend, 54-Byte-Kopf. Pixel (x, y) = (x, y, x^y, 255) als BGRA.
pub fn bmp32(w: u32, h: u32) -> Vec<u8> {
    let mut b = Vec::new();
    let size = 54 + w * h * 4;
    b.extend_from_slice(b"BM");
    u32le(&mut b, size);
    u32le(&mut b, 0);
    u32le(&mut b, 54);
    u32le(&mut b, 40);
    u32le(&mut b, w);
    u32le(&mut b, h);
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    u32le(&mut b, 0);
    u32le(&mut b, w * h * 4);
    for _ in 0..4 {
        u32le(&mut b, 0);
    }
    for row in (0..h).rev() {
        for x in 0..w {
            b.extend_from_slice(&[x as u8, row as u8, (x ^ row) as u8, 255]);
        }
    }
    b
}

/// Info-Block (Name, Autor, Beschreibung, Kennzeichen, Vorschau).
pub fn info_block(name: &str, author: &str, desc: &str, preview: Option<&[u8]>) -> Vec<u8> {
    let mut b = Vec::new();
    str16(&mut b, name);
    str16(&mut b, author);
    str16(&mut b, desc);
    match preview {
        Some(p) => {
            b.push(1);
            b.extend_from_slice(p);
        }
        None => b.push(0),
    }
    b
}

/// Eine ACS5-Ressource roh: Z = 0 mit Daten oder Z = 1 mit (U, Strom).
pub enum RawRes<'a> {
    Stored(&'a str, u8, &'a [u8]),
    Packed(&'a str, u8, u32, Vec<u8>),
    BadZ(&'a str, u8, u8),
}

pub fn acs5_payload(info: &[u8], res: &[RawRes<'_>]) -> Vec<u8> {
    let mut p = Vec::new();
    u32le(&mut p, info.len() as u32);
    p.extend_from_slice(info);
    u32le(&mut p, res.len() as u32);
    for r in res {
        match r {
            RawRes::Stored(name, ty, data) => {
                str16(&mut p, name);
                p.push(*ty);
                u32le(&mut p, data.len() as u32);
                p.push(0);
                p.extend_from_slice(data);
            }
            RawRes::Packed(name, ty, u, stream) => {
                str16(&mut p, name);
                p.push(*ty);
                u32le(&mut p, *u);
                p.push(1);
                u32le(&mut p, stream.len() as u32);
                p.extend_from_slice(stream);
            }
            RawRes::BadZ(name, ty, z) => {
                str16(&mut p, name);
                p.push(*ty);
                u32le(&mut p, 0);
                p.push(*z);
            }
        }
    }
    p
}

/// Kopf + XOR-Verschleierung nach Spec ACS5 §1/§2.
pub fn acs5_file(key: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut f = b"ACS5".to_vec();
    f.push(0);
    u32le(&mut f, 500);
    f.push(0);
    f.push(key.len() as u8);
    f.extend_from_slice(key);
    let s = f.len();
    for (i, b) in payload.iter().enumerate() {
        f.push(b ^ key[(s + i) % key.len()]);
    }
    f
}

/// Archiv (Spec ACS3/ACS4 §6) mit expliziten (Name, Offset, Größe) und Datenbereich.
pub fn archive(entries: &[(&str, u32, u32)], area: &[u8]) -> Vec<u8> {
    let mut a = Vec::new();
    u32le(&mut a, entries.len() as u32);
    for (n, off, size) in entries {
        str16(&mut a, n);
        u32le(&mut a, *off);
        u32le(&mut a, *size);
    }
    a.extend_from_slice(area);
    a
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    A,
    B,
    Acs4,
}

pub const MAGIC: u32 = 0x4143_5333;

/// ACS3/ACS4-Datei. `stream` = zlib-Strom des Archivs; `u` = Größenfeld (nur ACS4).
pub fn acs3_file(v: Variant, w: u32, info: Option<&[u8]>, u: u32, stream: &[u8]) -> Vec<u8> {
    let mut f = Vec::new();
    match v {
        Variant::A => {
            f.extend_from_slice(b"ACS3");
            f.push(2);
            u32le(&mut f, w);
        }
        Variant::B | Variant::Acs4 => {
            f.extend_from_slice(if v == Variant::B { b"ACS3" } else { b"ACS4" });
            f.push(if v == Variant::B { 6 } else { 0 });
            u32le(&mut f, if v == Variant::B { 0x0001_015E } else { 450 });
            u32le(&mut f, w);
            u32le(&mut f, info.map_or(0, |i| i.len() as u32));
        }
    }
    let s = f.len();
    let mut p = Vec::new();
    if let Some(i) = info {
        p.extend_from_slice(i);
    }
    let u_pos = p.len();
    if v == Variant::Acs4 {
        u32le(&mut p, u);
    }
    p.extend_from_slice(stream);
    let key = (w ^ MAGIC).to_le_bytes();
    let r4 = p.len() - p.len() % 4;
    for (i, &b) in p.iter().enumerate() {
        let is_u = v == Variant::Acs4 && (u_pos..u_pos + 4).contains(&i);
        if i < r4 && !is_u {
            f.push(b ^ key[i % 4]);
        } else {
            f.push(b);
        }
    }
    assert_eq!(f.len(), s + p.len());
    f
}

/// ACLIMG32 roh aus Chunks.
pub fn aclimg(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut b = b"ACLIMG32".to_vec();
    u32le(&mut b, 1);
    u32le(&mut b, chunks.len() as u32);
    for (id, d) in chunks {
        b.extend_from_slice(*id);
        u32le(&mut b, d.len() as u32);
        b.extend_from_slice(d);
    }
    b
}

pub fn bits(format: u32, w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    u32le(&mut b, format);
    u32le(&mut b, w);
    u32le(&mut b, h);
    b.extend_from_slice(px);
    b
}

pub fn bitz(format: u32, w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let z = zlib(px);
    let mut b = Vec::new();
    u32le(&mut b, format);
    u32le(&mut b, w);
    u32le(&mut b, h);
    u32le(&mut b, z.len() as u32);
    b.extend_from_slice(&z);
    b
}

pub fn layt(orient: u8, n: u32, a: [u32; 4], bm: [i32; 4], c: u8, d: [i32; 4]) -> Vec<u8> {
    let mut b = vec![orient];
    u32le(&mut b, n);
    for v in a {
        u32le(&mut b, v);
    }
    for v in bm {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.push(c);
    for v in d {
        b.extend_from_slice(&v.to_le_bytes());
    }
    assert_eq!(b.len(), 54);
    b
}

/// `draw`: u32 Flags, u8 Streckmodus (Spec §4.3).
pub fn draw(flags: u32, stretch: u8) -> Vec<u8> {
    let mut b = Vec::new();
    u32le(&mut b, flags);
    b.push(stretch);
    b
}

pub fn fram(a: u8, bv: u32, vals: &[u8]) -> Vec<u8> {
    let mut b = vec![a];
    u32le(&mut b, bv);
    b.extend_from_slice(vals);
    b
}

pub fn ifam(a: u8, bv: u32, vals: &[(u32, u32)]) -> Vec<u8> {
    let mut b = vec![a];
    u32le(&mut b, bv);
    for (x, y) in vals {
        u32le(&mut b, *x);
        u32le(&mut b, *y);
    }
    b
}

pub fn xdpi(d: u16) -> Vec<u8> {
    d.to_le_bytes().to_vec()
}

/// Fester 70-Byte-Kopf (ASEIMG32/MySknImg) + Pixel (+ Tabelle).
#[allow(clippy::too_many_arguments)]
pub fn legacy_img(
    sig: &[u8; 8],
    w: u32,
    h: u32,
    n: u16,
    orient: u8,
    a: [u32; 4],
    c: u8,
    d: [i32; 4],
    byte17: u8,
    px: &[u8],
    table: &[u8],
) -> Vec<u8> {
    let mut b = sig.to_vec();
    u32le(&mut b, 1);
    u32le(&mut b, w * h * 4);
    b.push(1); // 16
    b.push(byte17); // 17
    b.extend_from_slice(&n.to_le_bytes()); // 18
    b.extend_from_slice(&[0, 0]); // 20
    b.push(1); // 22
    b.push(4); // 23
    b.extend_from_slice(&[0, 0, 0]); // 24
    b.push(orient); // 27
    for v in a {
        u32le(&mut b, v);
    }
    b.push(c); // 44
    for v in d {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.push(0); // 61
    u32le(&mut b, w);
    u32le(&mut b, h);
    assert_eq!(b.len(), 70);
    b.extend_from_slice(px);
    b.extend_from_slice(table);
    b
}

/// Vormultiplizierte BGRA-Testpixel.
pub fn test_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut v = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let a = ((x * 37 + y * 11) % 256) as u8;
            v.extend_from_slice(&[a / 2, a / 3, a, a]);
        }
    }
    v
}

/// Ruft `f` für alle Präfixe (Schritt `step`) und einige Bitkipper auf; darf nie panisch werden.
pub fn fuzz<T>(data: &[u8], step: usize, f: impl Fn(&[u8]) -> T) {
    let mut i = 0;
    while i < data.len() {
        let _ = f(&data[..i]);
        i += step.max(1);
    }
    let mut seed: u64 = 0x1234_5678_9ABC_DEF0 ^ data.len() as u64;
    for _ in 0..300 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        if data.is_empty() {
            break;
        }
        let pos = (seed as usize) % data.len();
        let bit = (seed >> 40) as u8 % 8;
        let mut d = data.to_vec();
        d[pos] ^= 1 << bit;
        let _ = f(&d);
    }
}
