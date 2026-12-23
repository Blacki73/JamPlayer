//! Eigene, synthetische Testdateien für den Import (Z3): PNG, JPEG (Graustufen, nur
//! Gleichanteil), BMP (24/32 Bit), minimale TrueType-Schrift, FSXMLBIN-Skript. Keine fremden
//! Daten.

use jam_skin_format::script::{write_fsxml, Node};

/// PNG aus RGBA (ohne Vormultiplikation).
pub fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    jam_render::encode_png(w, h, rgba).unwrap()
}

/// RGBA-Testmuster: Farbverlauf, Alpha wechselnd (0, 128, 255).
pub fn pattern(w: u32, h: u32, alpha: bool) -> Vec<u8> {
    let mut v = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let a = if alpha {
                [0u8, 128, 255][((x + y) % 3) as usize]
            } else {
                255
            };
            v.extend_from_slice(&[(x * 40) as u8, (y * 50) as u8, 200, a]);
        }
    }
    v
}

/// Baseline-JPEG 8×8, Graustufen, überall `192` (nur Gleichanteil, Quantisierung 1).
pub fn jpeg_gray192() -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8];
    // DQT: Tabelle 0, alle 1
    v.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
    v.extend_from_slice(&[1u8; 64]);
    // SOF0: 8 Bit, 8×8, eine Komponente (Id 1, 1×1, Tabelle 0)
    v.extend_from_slice(&[
        0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x08, 0x00, 0x08, 0x01, 0x01, 0x11, 0x00,
    ]);
    // DHT DC 0: ein Code der Länge 1 für Kategorie 10
    v.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x00, 0x01]);
    v.extend_from_slice(&[0u8; 15]);
    v.push(10);
    // DHT AC 0: ein Code der Länge 1 für EOB (0x00)
    v.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x10, 0x01]);
    v.extend_from_slice(&[0u8; 15]);
    v.push(0x00);
    // SOS
    v.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
    // DC = 8·(192−128) = 512: Code 0, 10 Bit 1000000000; AC: EOB 0; Rest mit 1 auffüllen
    v.extend_from_slice(&[0x40, 0x0F]);
    v.extend_from_slice(&[0xFF, 0xD9]);
    v
}

/// BMP 24 Bit (von unten, Zeilen auf 4 Bytes aufgefüllt) bzw. 32 Bit mit Alpha.
pub fn bmp(w: u32, h: u32, rgba: &[u8], bits: u16) -> Vec<u8> {
    let bpp = u32::from(bits / 8);
    let row = (w * bpp).div_ceil(4) * 4;
    let size = row * h;
    let mut v = Vec::new();
    v.extend_from_slice(b"BM");
    v.extend_from_slice(&(54 + size).to_le_bytes());
    v.extend_from_slice(&[0; 4]);
    v.extend_from_slice(&54u32.to_le_bytes());
    v.extend_from_slice(&40u32.to_le_bytes());
    v.extend_from_slice(&(w as i32).to_le_bytes());
    v.extend_from_slice(&(h as i32).to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&bits.to_le_bytes());
    v.extend_from_slice(&[0; 4]);
    v.extend_from_slice(&size.to_le_bytes());
    v.extend_from_slice(&[0; 16]);
    for y in (0..h).rev() {
        let start = v.len();
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            v.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i]]);
            if bits == 32 {
                v.push(rgba[i + 3]);
            }
        }
        while !((v.len() - start) as u32).is_multiple_of(4) {
            v.push(0);
        }
    }
    v
}

/// Skript (FSXMLBIN) mit den Zeichenkettenliteralen `lits`.
pub fn script(lits: &[&str]) -> Vec<u8> {
    let mut body = Node::new("block");
    for l in lits {
        body = body.child(
            Node::new("expr")
                .child(Node::new("string").attr("text", format!("'{}'", l.replace('\'', "''")))),
        );
    }
    let root = Node::new("program").attr("name", "Test").child(body);
    write_fsxml(&root).unwrap()
}

fn be16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}

fn be32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_be_bytes());
}

/// Minimale TrueType-Schrift (`head`, `hhea`, `maxp`, `name`, leere Glyphen) mit Familie.
pub fn ttf(family: &str) -> Vec<u8> {
    let mut head = Vec::new();
    be32(&mut head, 0x0001_0000);
    be32(&mut head, 0x0001_0000);
    be32(&mut head, 0);
    be32(&mut head, 0x5F0F_3CF5);
    be16(&mut head, 0);
    be16(&mut head, 1000);
    head.extend_from_slice(&[0; 16]);
    for v in [0u16, 0, 600, 800] {
        be16(&mut head, v);
    }
    be16(&mut head, 0);
    be16(&mut head, 8);
    be16(&mut head, 2);
    be16(&mut head, 0);
    be16(&mut head, 0);
    let mut hhea = Vec::new();
    be32(&mut hhea, 0x0001_0000);
    be16(&mut hhea, 800);
    be16(&mut hhea, (-200i16) as u16);
    be16(&mut hhea, 0);
    be16(&mut hhea, 600);
    hhea.extend_from_slice(&[0; 22]);
    be16(&mut hhea, 1);
    let mut maxp = Vec::new();
    be32(&mut maxp, 0x0000_5000);
    be16(&mut maxp, 1);
    let fam: Vec<u8> = family
        .encode_utf16()
        .flat_map(|u| u.to_be_bytes())
        .collect();
    let mut name = Vec::new();
    be16(&mut name, 0);
    be16(&mut name, 1);
    be16(&mut name, 18);
    for v in [3u16, 1, 0x409, 1, fam.len() as u16, 0] {
        be16(&mut name, v);
    }
    name.extend_from_slice(&fam);
    let mut hmtx = Vec::new();
    be16(&mut hmtx, 500);
    be16(&mut hmtx, 0);
    let loca = vec![0u8; 4];
    let glyf = Vec::new();
    let tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
        (b"name", name),
    ];
    let mut out = Vec::new();
    be32(&mut out, 0x0001_0000);
    be16(&mut out, tables.len() as u16);
    for v in [64u16, 2, 48] {
        be16(&mut out, v);
    }
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend_from_slice(*tag);
        be32(&mut out, 0);
        be32(&mut out, (12 + 16 * tables.len() + body.len()) as u32);
        be32(&mut out, data.len() as u32);
        body.extend_from_slice(data);
        while body.len() % 4 != 0 {
            body.push(0);
        }
    }
    out.extend_from_slice(&body);
    out
}
