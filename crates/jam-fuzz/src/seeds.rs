//! Selbst erzeugte Startdateien (H1). Alles hier entsteht im Code aus den eigenen Schreibern
//! bzw. nach `docs/spec/**`; Audiodateien werden – falls die Encoder des Containers vorhanden
//! sind – aus einer eigenen Sinus-WAV erzeugt und im Arbeitsordner zwischengespeichert.
//! Keine Datei aus `testdata/thirdparty`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::script::source::compile_fsxml;
use jam_skin_format::xml::{write_sxml, write_text_xml, Element};
use jam_skin_format::{write_acs5, Resource, ResourceKind, Skin, SkinInfo};

use crate::Input;

#[path = "../../jam-audio/tests/synth/mod.rs"]
#[allow(dead_code, clippy::all)]
mod synth;

// ------------------------------------------------------------------ Bytes

pub fn u16le(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub fn u32le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

pub fn str16(out: &mut Vec<u8>, s: &str) {
    let u: Vec<u16> = s.encode_utf16().collect();
    u16le(out, u.len() as u16);
    for x in u {
        u16le(out, x);
    }
}

pub fn zlib(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

// ------------------------------------------------------------------ Skin

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Kleines Testbild (BGRA, vormultipliziert) im eigenen ACLIMG32-Schreiber.
pub fn aclimg(w: u32, h: u32, frames: u32, compressed: bool) -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w * frames {
            let a = ((x * 37 + y * 11) % 256) as u8;
            data.extend_from_slice(&[a / 2, a / 3, a, a]);
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w * frames,
            height: h,
            data,
            compressed,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: frames,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    write_aclimg32(&img).expect("ACLIMG32")
}

/// 32-Bit-BMP (54-Byte-Kopf, unten beginnend).
pub fn bmp32(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"BM".to_vec();
    u32le(&mut b, 54 + w * h * 4);
    u32le(&mut b, 0);
    u32le(&mut b, 54);
    u32le(&mut b, 40);
    u32le(&mut b, w);
    u32le(&mut b, h);
    u16le(&mut b, 1);
    u16le(&mut b, 32);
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

/// 24-Bit-BMP mit Zeilenauffüllung (andere Pfade des Lesers).
pub fn bmp24(w: u32, h: u32) -> Vec<u8> {
    let stride = (w * 3).div_ceil(4) * 4;
    let mut b = b"BM".to_vec();
    u32le(&mut b, 54 + stride * h);
    u32le(&mut b, 0);
    u32le(&mut b, 54);
    u32le(&mut b, 40);
    u32le(&mut b, w);
    u32le(&mut b, h);
    u16le(&mut b, 1);
    u16le(&mut b, 24);
    u32le(&mut b, 0);
    u32le(&mut b, stride * h);
    for _ in 0..4 {
        u32le(&mut b, 0);
    }
    for row in 0..h {
        let mut line: Vec<u8> = (0..w).flat_map(|x| [x as u8, row as u8, 7]).collect();
        line.resize(stride as usize, 0);
        b.extend_from_slice(&line);
    }
    b
}

/// Schema mit Formular, Menü-Eigenschaften und Farbe.
pub fn schema() -> Element {
    Element::new("skin")
        .child(
            Element::new("properties")
                .child(prop("Color", "$FF336699"))
                .child(prop("CompatibilityMode", "5")),
        )
        .child(Element::new("forms").child(Element::new("form").attr("name", "AIMPMainForm")))
}

/// Hauptformular: Container mit Textur, Knopf, Label mit Bindung und Ausdruck, Schieber.
pub fn main_form() -> Element {
    let place = |x: i32, y: i32, w: i32, h: i32| {
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}"))
    };
    let button = Element::new("control")
        .attr("class", "Button")
        .attr("name", "Btn")
        .child(
            Element::new("properties")
                .child(place(4, 4, 16, 15))
                .child(prop("Skin", "btn"))
                .child(prop("Hint", "Knopf")),
        );
    let mut bindings = Element::new("property").attr("name", "Bindings");
    bindings.children = vec![Element::new("link")
        .attr("Source", "prvPlayerPosition")
        .attr("SourcePin", "Value")
        .attr("TargetPin", "Text")
        .attr("Expression", "Value * 2 + 1")];
    let label = Element::new("control")
        .attr("class", "Label")
        .attr("name", "Lbl")
        .child(
            Element::new("properties")
                .child(place(24, 4, 60, 14))
                .child(prop("Text", "Hallo %d"))
                .child(bindings),
        );
    let slider = Element::new("control")
        .attr("class", "Slider")
        .attr("name", "Sl")
        .child(
            Element::new("properties")
                .child(place(4, 24, 80, 10))
                .child(prop("Skin", "btn"))
                .child(prop("Script", "scr")),
        );
    let mut controls = Element::new("controls");
    controls.children = vec![button, label, slider];
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(prop("Texture", "bg"))
                .child(prop("SizeMinimal", "50,20")),
        )
        .child(controls);
    Element::new("layout").child(Element::new("items").child(root))
}

pub const SCRIPT: &str = "\
function Twice(x: Integer): Integer;\nbegin\n  Result := x * 2;\nend;\n\
procedure Execute(EventData: TComponent);\nvar i, n: Integer; s: string;\nbegin\n\
  n := 2; s := 'a';\n  for i := 1 to 5 do\n  begin\n    s := s + IntToStr(Twice(i));\n  end;\n\
  while Length(s) < 20 do s := s + Copy('xyz', 2, 1);\n\
  if (n > 3) and not (s = '') then n := 0 else n := n + 1;\n\
  case n of\n    1: s := Format('%d-%s', n, s);\n  else\n    s := Uppercase(s);\n  end;\n\
  try\n    n := StrToInt(s);\n  finally\n    n := n - 1;\n  end;\nend;\n";

pub fn language() -> Vec<u8> {
    let text = "[SkinCustoms]\r\n1=Abspielen\r\n2=Pause\r\n300=Täst ÄÖÜ\r\n";
    let mut b = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        u16le(&mut b, u);
    }
    b
}

/// Ein vollständiger kleiner Skin mit allen Ressourcenarten.
pub fn skin() -> Skin {
    let mut s = Skin::new(Some(SkinInfo {
        name: "Fuzz".into(),
        author: "JamPlayer".into(),
        description: "selbst erzeugt".into(),
        preview: Some(bmp24(4, 3)),
        meta: Vec::new(),
    }));
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&schema()).expect("SXML"),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "AIMPMainForm".into(),
        data: write_sxml(&main_form()).expect("SXML"),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Image,
        name: "bg".into(),
        data: aclimg(20, 10, 1, true),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Image,
        name: "btn".into(),
        data: aclimg(4, 4, 3, false),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Bitmap,
        name: "bmp".into(),
        data: bmp32(3, 2),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "scr".into(),
        data: compile_fsxml(SCRIPT).expect("Skript"),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Language,
        name: "German".into(),
        data: language(),
    });
    s
}

/// ACS5-Nutzdaten (unverschleiert) mit ungepackten Ressourcen (Spec ACS5 §3).
pub fn acs5_payload(s: &Skin) -> Vec<u8> {
    let mut info = Vec::new();
    if let Some(i) = &s.info {
        str16(&mut info, &i.name);
        str16(&mut info, &i.author);
        str16(&mut info, &i.description);
        info.push(0);
    }
    let mut p = Vec::new();
    u32le(&mut p, info.len() as u32);
    p.extend_from_slice(&info);
    u32le(&mut p, s.resources.len() as u32);
    for (k, r) in s.resources.iter().enumerate() {
        str16(&mut p, &r.name);
        p.push(kind_byte(r.kind));
        u32le(&mut p, r.data.len() as u32);
        if k % 3 == 2 {
            // einige gepackt, damit beide Wege im Korpus sind
            let z = zlib(&r.data);
            p.push(1);
            u32le(&mut p, z.len() as u32);
            p.extend_from_slice(&z);
        } else {
            p.push(0);
            p.extend_from_slice(&r.data);
        }
    }
    p
}

fn kind_byte(k: ResourceKind) -> u8 {
    match k {
        ResourceKind::Image => 1,
        ResourceKind::ImageSet => 2,
        ResourceKind::Layout => 3,
        ResourceKind::Font => 4,
        ResourceKind::Bitmap => 5,
        ResourceKind::Language => 6,
        ResourceKind::Script => 7,
        _ => 3,
    }
}

/// ACS5-Kopf und XOR-Verschleierung (Spec ACS5 §1/§2) um unverschleierte Nutzdaten.
pub fn acs5_wrap(key: &[u8], payload: &[u8]) -> Vec<u8> {
    let key = if key.is_empty() { &[7u8][..] } else { key };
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

/// Archiv (Spec ACS3/ACS4 §6) aus (Name, Daten).
pub fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut a = Vec::new();
    u32le(&mut a, entries.len() as u32);
    let mut off = 0u32;
    for (n, d) in entries {
        str16(&mut a, n);
        u32le(&mut a, off);
        u32le(&mut a, d.len() as u32);
        off += d.len() as u32;
    }
    for (_, d) in entries {
        a.extend_from_slice(d);
    }
    a
}

const ACS3_MAGIC: u32 = 0x4143_5333;

/// ACS3 (Variante A = 0, B = 1) bzw. ACS4 (2) um ein unverpacktes Archiv (Spec ACS3/ACS4).
pub fn acs3_wrap(variant: u8, archive: &[u8]) -> Vec<u8> {
    let w = 3u32;
    let mut info = Vec::new();
    str16(&mut info, "Alt");
    str16(&mut info, "Ich");
    str16(&mut info, "");
    info.push(0);
    let mut f = Vec::new();
    match variant % 3 {
        0 => {
            f.extend_from_slice(b"ACS3");
            f.push(2);
            u32le(&mut f, w);
            info.clear();
        }
        v => {
            f.extend_from_slice(if v == 1 { b"ACS3" } else { b"ACS4" });
            f.push(if v == 1 { 6 } else { 0 });
            u32le(&mut f, if v == 1 { 0x0001_015E } else { 450 });
            u32le(&mut f, w);
            u32le(&mut f, info.len() as u32);
        }
    }
    let mut p = info;
    let u_pos = p.len();
    let acs4 = variant % 3 == 2;
    if acs4 {
        u32le(&mut p, archive.len() as u32);
    }
    p.extend_from_slice(&zlib(archive));
    let key = (w ^ ACS3_MAGIC).to_le_bytes();
    let r4 = p.len() - p.len() % 4;
    for (i, &b) in p.iter().enumerate() {
        let is_u = acs4 && (u_pos..u_pos + 4).contains(&i);
        f.push(if i < r4 && !is_u { b ^ key[i % 4] } else { b });
    }
    f
}

/// ACS2 (Version 2 oder 3) um (Name, Daten).
pub fn acs2_file(version: u8, entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut f = b"ACSP".to_vec();
    f.push(version);
    let mut names = vec![0u8; 0x48 - 5];
    names[..4].copy_from_slice(b"Name");
    f.extend_from_slice(&names);
    u32le(&mut f, entries.len() as u32);
    let mut raw = Vec::new();
    for (n, d) in entries {
        if version == 2 {
            let mut nb = [0u8; 32];
            nb[..n.len().min(32)].copy_from_slice(&n.as_bytes()[..n.len().min(32)]);
            raw.extend_from_slice(&nb);
        } else {
            raw.push(n.len() as u8);
            raw.extend_from_slice(n.as_bytes());
        }
        u32le(&mut raw, d.len() as u32);
        raw.extend_from_slice(d);
    }
    f.extend_from_slice(&zlib(&raw));
    f
}

/// Text-XML-Layout im Stil der ACS3-Skins.
pub fn text_layout() -> Vec<u8> {
    write_text_xml(&main_form()).into_bytes()
}

/// Archiv-Einträge eines alten Skins (Text-XML, BMP, INI).
pub fn legacy_entries() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("skin.xml", text_layout()),
        ("main.bmp", bmp24(5, 3)),
        ("btn.bmp", bmp32(4, 4)),
        (
            "skin.ini",
            b"[Main]\r\nColor=$00FF00\r\nFont=Tahoma,8\r\n[Buttons]\r\nPlay=1,2,16,16\r\n".to_vec(),
        ),
    ]
}

/// Alle Skin-Containerdateien.
pub fn skin_files() -> Vec<Input> {
    let s = skin();
    let mut v = vec![Input::new(
        write_acs5(&s, &[7u8; 16]).expect("ACS5").data,
        "acs5",
    )];
    v.push(Input::new(acs5_wrap(&[3, 1, 4], &acs5_payload(&s)), "acs5"));
    let e = legacy_entries();
    let refs: Vec<(&str, &[u8])> = e.iter().map(|(n, d)| (*n, d.as_slice())).collect();
    let arc = archive(&refs);
    for variant in 0..3 {
        v.push(Input::new(acs3_wrap(variant, &arc), "acs3"));
    }
    v.push(Input::new(acs2_file(2, &refs), "acs"));
    v.push(Input::new(acs2_file(3, &refs), "acs"));
    v
}

// ------------------------------------------------------------------ Tags

/// ID3v2.3/2.4-Tag mit Text-, Kommentar-, Bild- und Liedtext-Rahmen.
pub fn id3v2(version: u8) -> Vec<u8> {
    let mut frames = Vec::new();
    let mut frame = |id: &[u8; 4], body: &[u8]| {
        frames.extend_from_slice(id);
        let n = body.len() as u32;
        if version == 4 {
            // syncsafe
            frames.extend_from_slice(&[
                ((n >> 21) & 0x7F) as u8,
                ((n >> 14) & 0x7F) as u8,
                ((n >> 7) & 0x7F) as u8,
                (n & 0x7F) as u8,
            ]);
        } else {
            frames.extend_from_slice(&n.to_be_bytes());
        }
        frames.extend_from_slice(&[0, 0]);
        frames.extend_from_slice(body);
    };
    frame(b"TIT2", b"\x00Titel");
    frame(b"TPE1", b"\x01\xFF\xFEK\x00\xFCn\x00s\x00t\x00");
    frame(b"TALB", b"\x03Album \xC3\xA4");
    frame(b"TRCK", b"\x003/12");
    frame(b"TXXX", b"\x00REPLAYGAIN_TRACK_GAIN\x00-6.5 dB");
    frame(b"COMM", b"\x00deu\x00Kommentar");
    frame(b"USLT", b"\x00deu\x00[00:01.00]Zeile");
    frame(b"APIC", b"\x00image/png\x00\x03\x00\x89PNG\r\n\x1a\n0000");
    frame(b"POPM", b"a@b\x00\x80\x00\x00\x00\x05");
    let mut t = b"ID3".to_vec();
    t.extend_from_slice(&[version, 0, 0]);
    let n = frames.len() as u32;
    t.extend_from_slice(&[
        ((n >> 21) & 0x7F) as u8,
        ((n >> 14) & 0x7F) as u8,
        ((n >> 7) & 0x7F) as u8,
        (n & 0x7F) as u8,
    ]);
    t.extend_from_slice(&frames);
    t
}

/// APEv2-Tag mit Kopf und Fuß.
pub fn apev2() -> Vec<u8> {
    let mut items = Vec::new();
    let mut n = 0u32;
    for (k, v, flags) in [
        ("Title", &b"Titel"[..], 0u32),
        ("Artist", b"K\xC3\xBCnstler", 0),
        ("Track", b"3/12", 0),
        ("Cover Art (Front)", b"cover.png\x00\x89PNG\r\n\x1a\n", 2),
    ] {
        u32le(&mut items, v.len() as u32);
        u32le(&mut items, flags);
        items.extend_from_slice(k.as_bytes());
        items.push(0);
        items.extend_from_slice(v);
        n += 1;
    }
    let size = items.len() as u32 + 32;
    let head = |footer: bool| {
        let mut h = b"APETAGEX".to_vec();
        u32le(&mut h, 2000);
        u32le(&mut h, size);
        u32le(&mut h, n);
        u32le(&mut h, 0x8000_0000 | if footer { 0 } else { 0x2000_0000 });
        h.extend_from_slice(&[0; 8]);
        h
    };
    let mut t = head(false);
    t.extend_from_slice(&items);
    t.extend_from_slice(&head(true));
    t
}

/// ID3v1.1-Tag (128 Byte).
pub fn id3v1() -> [u8; 128] {
    let mut t = [0u8; 128];
    t[..3].copy_from_slice(b"TAG");
    t[3..8].copy_from_slice(b"Titel");
    t[33..39].copy_from_slice(b"Kuenst");
    t[63..68].copy_from_slice(b"Album");
    t[93..97].copy_from_slice(b"2026");
    t[126] = 3;
    t[127] = 12;
    t
}

/// RIFF/WAVE mit `LIST/INFO` und ID3-Abschnitt.
pub fn wav(frames: usize, ch: u16, rate: u32, info: bool) -> Vec<u8> {
    let mut data = Vec::new();
    for i in 0..frames {
        for c in 0..ch {
            let v = ((i as f64 * (440.0 + 110.0 * f64::from(c)) * std::f64::consts::TAU
                / f64::from(rate))
            .sin()
                * 12000.0) as i16;
            data.extend_from_slice(&v.to_le_bytes());
        }
    }
    let mut fmt = Vec::new();
    u16le(&mut fmt, 1);
    u16le(&mut fmt, ch);
    u32le(&mut fmt, rate);
    u32le(&mut fmt, rate * u32::from(ch) * 2);
    u16le(&mut fmt, ch * 2);
    u16le(&mut fmt, 16);
    let mut body = b"WAVE".to_vec();
    let mut chunk = |id: &[u8; 4], d: &[u8]| {
        body.extend_from_slice(id);
        u32le(&mut body, d.len() as u32);
        body.extend_from_slice(d);
        if d.len() % 2 == 1 {
            body.push(0);
        }
    };
    chunk(b"fmt ", &fmt);
    chunk(b"data", &data);
    if info {
        let mut list = b"INFO".to_vec();
        for (id, v) in [(b"INAM", &b"Titel\0"[..]), (b"IART", b"Kuenstler\0")] {
            list.extend_from_slice(id);
            u32le(&mut list, v.len() as u32);
            list.extend_from_slice(v);
        }
        chunk(b"LIST", &list);
        chunk(b"id3 ", &id3v2(3));
    }
    let mut f = b"RIFF".to_vec();
    u32le(&mut f, body.len() as u32);
    f.extend_from_slice(&body);
    f
}

/// Startdateien der Tag-Leser (ohne Encoder).
pub fn tag_files() -> Vec<Input> {
    let mut mp3 = id3v2(3);
    mp3.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x64]);
    mp3.extend_from_slice(&[0u8; 413]);
    mp3.extend_from_slice(&apev2());
    mp3.extend_from_slice(&id3v1());
    vec![
        Input::new(id3v2(3), "mp3"),
        Input::new(id3v2(4), "mp3"),
        Input::new(mp3, "mp3"),
        Input::new(apev2(), "ape"),
        Input::new(id3v1().to_vec(), "mp3"),
        Input::new(wav(64, 2, 44100, true), "wav"),
    ]
}

// ------------------------------------------------------------------ DSD, Tracker, MIDI

pub fn dsd_files(work: &Path) -> Vec<Input> {
    let dir = work.join("synth");
    let _ = std::fs::create_dir_all(&dir);
    let bits = synth::dsd_bits(0.01);
    let tag = synth::id3("Titel", "Kuenstler");
    let mut v = Vec::new();
    let dsf = dir.join("a.dsf");
    synth::write_dsf(&dsf, &bits, &tag);
    let dff = dir.join("a.dff");
    synth::write_dff(&dff, &bits, "Titel", &tag, false);
    for (p, ext) in [(dsf, "dsf"), (dff, "dff")] {
        if let Ok(d) = std::fs::read(&p) {
            v.push(Input::new(d, ext));
        }
    }
    v
}

pub fn module_files() -> Vec<Input> {
    vec![
        Input::new(synth::build_mod(false), "mod"),
        Input::new(synth::build_mod(true), "mod"),
        Input::new(synth::build_s3m(), "s3m"),
        Input::new(synth::build_xm(), "xm"),
        Input::new(synth::build_it(), "it"),
    ]
}

pub fn midi_files() -> Vec<Input> {
    vec![Input::new(synth::build_mid(100), "mid")]
}

pub fn sf2() -> Vec<u8> {
    synth::build_sf2()
}

/// AC-3- bzw. DTS-Rahmenköpfe (Syncwort und Felder, sonst Nullen).
pub fn elementary_files() -> Vec<Input> {
    let mut ac3 = vec![0x0B, 0x77, 0, 0, 0x14, 0x40, 0x43, 0xE0];
    ac3.resize(256 * 2, 0);
    let mut dts = vec![
        0x7F, 0xFE, 0x80, 0x01, 0xFC, 0x3C, 0x7F, 0xF8, 0x3D, 0x6C, 0x00,
    ];
    dts.resize(1024, 0);
    vec![Input::new(ac3, "ac3"), Input::new(dts, "dts")]
}

// ------------------------------------------------------------------ Audio über Encoder

fn have(tool: &str) -> bool {
    Command::new(tool)
        .arg("--help")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

fn run(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Kodierte Audiodateien aus einer eigenen WAV (0,1 s), soweit die Encoder vorhanden sind.
/// Zwischengespeichert in `work/audio`; fehlende Encoder werden übersprungen.
pub fn encoded_audio(work: &Path) -> Vec<Input> {
    let dir = work.join("audio");
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("src.wav");
    if !wav_path.exists() {
        let _ = std::fs::write(&wav_path, wav(4410, 2, 44100, false));
    }
    let w = wav_path.to_string_lossy().into_owned();
    let p = |n: &str| -> PathBuf { dir.join(n) };
    let s = |p: &PathBuf| p.to_string_lossy().into_owned();
    let jobs: Vec<(&str, PathBuf, Vec<String>)> = vec![
        (
            "flac",
            p("a.flac"),
            vec![
                "-s",
                "-f",
                "-T",
                "TITLE=Titel",
                "-T",
                "ARTIST=Kuenstler",
                "-o",
            ]
            .into_iter()
            .map(String::from)
            .chain([s(&p("a.flac")), w.clone()])
            .collect(),
        ),
        (
            "lame",
            p("a.mp3"),
            vec![
                "--quiet".into(),
                "--tt".into(),
                "Titel".into(),
                "--ta".into(),
                "Kuenstler".into(),
                w.clone(),
                s(&p("a.mp3")),
            ],
        ),
        (
            "oggenc",
            p("a.ogg"),
            vec![
                "-Q".into(),
                "-t".into(),
                "Titel".into(),
                "-o".into(),
                s(&p("a.ogg")),
                w.clone(),
            ],
        ),
        (
            "opusenc",
            p("a.opus"),
            vec![
                "--quiet".into(),
                "--title".into(),
                "Titel".into(),
                w.clone(),
                s(&p("a.opus")),
            ],
        ),
        (
            "wavpack",
            p("a.wv"),
            vec![
                "-q".into(),
                "-y".into(),
                "-w".into(),
                "Title=Titel".into(),
                w.clone(),
                "-o".into(),
                s(&p("a.wv")),
            ],
        ),
        (
            "ttaenc",
            p("a.tta"),
            vec!["-e".into(), w.clone(), "-o".into(), s(&p("a.tta"))],
        ),
        (
            "mac",
            p("a.ape"),
            vec![w.clone(), s(&p("a.ape")), "-c2000".into()],
        ),
        (
            "ffmpeg",
            p("a.m4a"),
            ff(&w, &["-c:a", "aac", "-b:a", "64k"], &s(&p("a.m4a"))),
        ),
        (
            "ffmpeg",
            p("b.m4a"),
            ff(&w, &["-c:a", "alac"], &s(&p("b.m4a"))),
        ),
        (
            "ffmpeg",
            p("a.ac3"),
            ff(&w, &["-c:a", "ac3", "-b:a", "96k"], &s(&p("a.ac3"))),
        ),
        ("ffmpeg", p("a.aiff"), ff(&w, &[], &s(&p("a.aiff")))),
        (
            "ffmpeg",
            p("a.mka"),
            ff(&w, &["-c:a", "flac"], &s(&p("a.mka"))),
        ),
        (
            "ffmpeg",
            p("a.aac"),
            ff(&w, &["-c:a", "aac", "-b:a", "64k"], &s(&p("a.aac"))),
        ),
        (
            "ffmpeg",
            p("a.eac3"),
            ff(&w, &["-c:a", "eac3", "-b:a", "96k"], &s(&p("a.eac3"))),
        ),
        (
            "ffmpeg",
            p("a.dts"),
            ff(
                &w,
                &["-strict", "-2", "-c:a", "dca", "-ar", "44100"],
                &s(&p("a.dts")),
            ),
        ),
        (
            "mpcenc",
            p("a.mpc"),
            vec!["--silent".into(), w.clone(), s(&p("a.mpc"))],
        ),
    ];
    let mut out = vec![Input::new(wav(4410, 2, 44100, true), "wav")];
    // Musepack SV7 (H5): kein SV7-Kodierer im Container, daher über jam-audio erzeugt
    let tone: Vec<i16> = (0..4410 * 2)
        .map(|i| ((i * 37) % 2000) as i16 - 1000)
        .collect();
    out.push(Input::new(jam_audio::lossy::sv7_test_file(&tone), "mpc"));
    let mut checked: Vec<(&str, bool)> = Vec::new();
    for (tool, path, args) in jobs {
        if !path.exists() {
            let ok = match checked.iter().find(|(t, _)| *t == tool) {
                Some(&(_, ok)) => ok,
                None => {
                    let ok = have(tool);
                    checked.push((tool, ok));
                    ok
                }
            };
            if !ok {
                continue;
            }
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            if !run(tool, &a) {
                let _ = std::fs::remove_file(&path);
                continue;
            }
        }
        if let Ok(d) = std::fs::read(&path) {
            let ext = match path.extension().and_then(|e| e.to_str()) {
                Some("flac") => "flac",
                Some("mp3") => "mp3",
                Some("ogg") => "ogg",
                Some("opus") => "opus",
                Some("wv") => "wv",
                Some("tta") => "tta",
                Some("ape") => "ape",
                Some("m4a") => "m4a",
                Some("ac3") => "ac3",
                Some("aiff") => "aiff",
                Some("mka") => "mka",
                Some("aac") => "aac",
                Some("eac3") => "eac3",
                Some("dts") => "dts",
                Some("mpc") => "mpc",
                _ => "bin",
            };
            out.push(Input::new(d, ext));
        }
    }
    out
}

fn ff(input: &str, codec: &[&str], out: &str) -> Vec<String> {
    let mut v: Vec<String> = ["-v", "quiet", "-y", "-i", input, "-metadata", "title=Titel"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    v.extend(codec.iter().map(|s| s.to_string()));
    v.push(out.to_string());
    v
}

// ------------------------------------------------------------------ Playlists

pub fn playlists() -> Vec<Input> {
    vec![
        Input::new(
            "#EXTM3U\n#EXTINF:123,Künstler - Titel\n/musik/a.mp3\n#EXTINF:-1,Radio\n\
             http://127.0.0.1:8000/live\nrelativ/b.flac\nfile:///musik/c%20d.ogg\n",
            "m3u",
        ),
        Input::new(
            "\u{FEFF}#EXTM3U\n#EXTINF:5 tvg-logo=\"x\",Ä\n../ö.wav\n#EXT-X-STREAM-INF:BANDWIDTH=1\n",
            "m3u8",
        ),
        Input::new(
            "[playlist]\nNumberOfEntries=2\nFile1=/musik/a.mp3\nTitle1=Eins\nLength1=60\n\
             File2=http://127.0.0.1/x\nTitle2=Zwei\nLength2=-1\nVersion=2\n",
            "pls",
        ),
        Input::new(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" \
             xmlns=\"http://xspf.org/ns/0/\"><title>L</title><trackList><track>\
             <location>file:///musik/a.mp3</location><title>T</title><creator>K</creator>\
             <album>A</album><duration>61000</duration><trackNum>3</trackNum></track>\
             <track><location>http://127.0.0.1/s</location></track></trackList></playlist>\n",
            "xspf",
        ),
        Input::new(
            "REM GENRE Jazz\nREM DATE 2026\nPERFORMER \"K\"\nTITLE \"Album\"\n\
             FILE \"a.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Eins\"\n    INDEX 00 00:00:00\n\
             INDEX 01 00:00:33\n  TRACK 02 AUDIO\n    PERFORMER \"P\"\n    INDEX 01 01:02:74\n\
             FILE \"b.flac\" FLAC\n  TRACK 03 AUDIO\n    INDEX 01 00:00:00\n",
            "cue",
        ),
        Input::new(
            "#-----SUMMARY-----#\r\nID={X}\r\nName=Meine Liste\r\nPlaybackCursor=1\r\n\r\n\
             #-----SETTINGS-----#\r\nFlags=2047\r\n\r\n#-----CONTENT-----#\r\n-Z:\\musik\r\n\
             Z:\\musik\\a.wav|Titel|Int|Alb|AInt|Gen|2026|7|2|Komp|Verl|1411|2|44100|95000|1|0|1|0||||16||WAV||\r\n\
             http://127.0.0.1:8000/live|Sender||||||||||||||0|\r\n",
            "aimppl4",
        ),
    ]
}

// ------------------------------------------------------------------ Netz

pub fn icy_blocks() -> Vec<Input> {
    vec![
        Input::new(
            &b"StreamTitle='K\xC3\xBCnstler - Titel';StreamUrl='http://x/';\0\0\0"[..],
            "icy",
        ),
        Input::new(&b"StreamTitle='It''s \\'ok\\'';\0"[..], "icy"),
        Input::new(&b"StreamTitle='\xE4\xF6';"[..], "icy"),
    ]
}

pub fn hls_lists() -> Vec<Input> {
    vec![
        Input::new(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-STREAM-INF:BANDWIDTH=128000,CODECS=\"mp4a.40.2\"\n\
             lo/index.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=256000,RESOLUTION=1x1\nhttp://127.0.0.1/hi.m3u8\n\
             #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"de\",URI=\"de.m3u8\"\n",
            "m3u8",
        ),
        Input::new(
            "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:42\n\
             #EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\",IV=0x000102030405060708090A0B0C0D0E0F\n\
             #EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:6.0,Titel\nseg42.ts\n\
             #EXT-X-PROGRAM-DATE-TIME:2026-12-24T12:00:00Z\n#EXTINF:5.5,\nseg43.aac\n\
             #EXT-X-DISCONTINUITY\n#EXTINF:6,\n/abs/seg44.mp4\n#EXT-X-ENDLIST\n",
            "m3u8",
        ),
    ]
}

pub fn feeds() -> Vec<Input> {
    vec![
        Input::new(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" \
             xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" \
             xmlns:content=\"http://purl.org/rss/1.0/modules/content/\"><channel>\
             <title>Podcast &amp; Co</title><link>http://127.0.0.1/</link>\
             <description><![CDATA[<p>Hallo <b>Welt</b></p>]]></description>\
             <itunes:author>Ich</itunes:author><itunes:image href=\"img.png\"/>\
             <item><title>Folge 1</title><guid isPermaLink=\"false\">g1</guid>\
             <pubDate>Thu, 24 Dec 2026 12:00:00 +0100</pubDate>\
             <enclosure url=\"ep1.mp3\" length=\"1234\" type=\"audio/mpeg\"/>\
             <itunes:duration>01:02:03</itunes:duration><content:encoded>&lt;p&gt;x&lt;/p&gt;</content:encoded></item>\
             <item><title>Folge 2</title><enclosure url=\"http://127.0.0.1/ep2.m4a\" type=\"audio/mp4\"/>\
             <itunes:duration>125</itunes:duration><pubDate>2026-12-01T10:00:00Z</pubDate></item>\
             </channel></rss>\n",
            "xml",
        ),
        Input::new(
            "<?xml version=\"1.0\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\"><title type=\"html\">A&lt;b&gt;</title>\
             <link href=\"http://127.0.0.1/\"/><author><name>Ich</name></author>\
             <entry><id>e1</id><title>Eintrag</title><updated>2026-12-24T12:00:00+01:00</updated>\
             <link rel=\"enclosure\" href=\"e1.ogg\" type=\"audio/ogg\" length=\"9\"/>\
             <summary>Text</summary></entry></feed>\n",
            "xml",
        ),
        Input::new(
            &b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><rss><channel><title>\xE4</title>\
               <item><title>\xF6</title><enclosure url=\"a.mp3\"/></item></channel></rss>"[..],
            "xml",
        ),
    ]
}

pub fn opml() -> Vec<Input> {
    vec![Input::new(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\"><head><title>Abos</title></head>\
         <body><outline text=\"Gruppe\"><outline type=\"rss\" text=\"A\" title=\"A\" \
         xmlUrl=\"http://127.0.0.1/a.xml\" htmlUrl=\"http://127.0.0.1/\"/></outline>\
         <outline text=\"B\" xmlUrl=\"http://127.0.0.1/b.xml\"/></body></opml>\n",
        "opml",
    )]
}

pub fn json_docs() -> Vec<Input> {
    vec![
        Input::new(
            r#"[{"stationuuid":"u1","name":" Eigener Sender ","url":"http://h/a.pls",
            "url_resolved":"","codec":"MP3","bitrate":"128","hls":0,"favicon":"",
            "tags":"jazz, ,pop","countrycode":"de","language":"german","votes":5,
            "clickcount":7,"lastcheckok":1},{"stationuuid":"u2","name":"Zwei",
            "url_resolved":"http://127.0.0.1/x","bitrate":64,"hls":1,"lastcheckok":0}]"#,
            "rb",
        ),
        Input::new(
            r#"{"resultCount":2,"results":[{"collectionName":"Pod","trackName":"T",
            "artistName":"Ich","primaryGenreName":"Tech","feedUrl":"http://127.0.0.1/f.xml",
            "artworkUrl600":"http://127.0.0.1/a.jpg","collectionViewUrl":"http://127.0.0.1/"},
            {"trackName":"Ohne Feed"}]}"#,
            "itunes",
        ),
    ]
}

/// MPEG-TS mit PAT, PMT und einem PES mit ADTS-Rahmen (selbst gebaut).
pub fn ts_stream() -> Vec<u8> {
    fn packet(pid: u16, start: bool, cc: u8, payload: &[u8]) -> Vec<u8> {
        let mut p = vec![
            0x47,
            (u8::from(start) << 6) | ((pid >> 8) as u8 & 0x1F),
            pid as u8,
            0x10 | (cc & 0x0F),
        ];
        p.extend_from_slice(payload);
        p.resize(188, 0xFF);
        p
    }
    let pat = [
        0, 0x00, 0xB0, 0x0D, 0x00, 0x01, 0xC1, 0x00, 0x00, 0x00, 0x01, 0xF0, 0x00, 0, 0, 0, 0,
    ];
    let pmt = [
        0, 0x02, 0xB0, 0x12, 0x00, 0x01, 0xC1, 0x00, 0x00, 0xE1, 0x00, 0xF0, 0x00, 0x0F, 0xE1,
        0x00, 0xF0, 0x00, 0, 0, 0, 0,
    ];
    let mut adts = vec![0xFF, 0xF1, 0x50, 0x80, 0x02, 0x1F, 0xFC];
    adts.extend_from_slice(&[0x21, 0x10, 0x04, 0x60, 0x8C, 0x1C]);
    let len = adts.len();
    adts[3] = (adts[3] & 0xFC) | ((len >> 11) & 3) as u8;
    adts[4] = (len >> 3) as u8;
    adts[5] = (((len & 7) << 5) as u8) | 0x1F;
    let mut pes = vec![0, 0, 1, 0xC0, 0, (adts.len() + 3) as u8, 0x80, 0, 0];
    pes.extend_from_slice(&adts);
    let mut s = packet(0, true, 0, &pat);
    s.extend(packet(0x1000, true, 0, &pmt));
    s.extend(packet(0x100, true, 0, &pes));
    s.extend(packet(0x100, true, 1, &pes));
    s
}

/// fMP4-Initialisierung (ftyp, moov/trak/mdia/minf/stbl/stsd/mp4a/esds) und ein Fragment.
pub fn fmp4_stream() -> Vec<u8> {
    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    }
    let asc = [0x12u8, 0x10];
    let mut esds = vec![0, 0, 0, 0];
    esds.extend_from_slice(&[0x03, 0x19, 0x00, 0x01, 0x00]);
    esds.extend_from_slice(&[
        0x04, 0x11, 0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ]);
    esds.extend_from_slice(&[0x05, 0x02]);
    esds.extend_from_slice(&asc);
    esds.extend_from_slice(&[0x06, 0x01, 0x02]);
    let mut mp4a = vec![0u8; 6];
    mp4a.extend_from_slice(&[0, 1]);
    mp4a.extend_from_slice(&[0u8; 8]);
    mp4a.extend_from_slice(&[0, 2, 0, 16, 0, 0, 0, 0]);
    mp4a.extend_from_slice(&(44100u32 << 16).to_be_bytes());
    mp4a.extend(bx(b"esds", &esds));
    let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
    stsd.extend(bx(b"mp4a", &mp4a));
    let stbl = bx(b"stbl", &bx(b"stsd", &stsd));
    let minf = bx(b"minf", &stbl);
    let mut mdhd = vec![0u8; 12];
    mdhd.extend_from_slice(&44100u32.to_be_bytes());
    mdhd.extend_from_slice(&[0u8; 8]);
    let mut mdia = bx(b"mdhd", &mdhd);
    mdia.extend(bx(
        b"hdlr",
        b"\0\0\0\0\0\0\0\0soun\0\0\0\0\0\0\0\0\0\0\0\0\0",
    ));
    mdia.extend(minf);
    let mut tkhd = vec![0u8; 12];
    tkhd.extend_from_slice(&1u32.to_be_bytes());
    tkhd.resize(84, 0);
    let mut trak = bx(b"tkhd", &tkhd);
    trak.extend(bx(b"mdia", &mdia));
    let moov = bx(b"moov", &bx(b"trak", &trak));
    let mut s = bx(b"ftyp", b"iso6\0\0\0\0iso6mp41");
    s.extend(moov);
    let mut trun = vec![0, 0, 0x03, 0x01];
    trun.extend_from_slice(&1u32.to_be_bytes());
    trun.extend_from_slice(&0u32.to_be_bytes());
    trun.extend_from_slice(&1024u32.to_be_bytes());
    trun.extend_from_slice(&6u32.to_be_bytes());
    let mut tfhd = vec![0, 0x02, 0, 0];
    tfhd.extend_from_slice(&1u32.to_be_bytes());
    let mut traf = bx(b"tfhd", &tfhd);
    traf.extend(bx(b"trun", &trun));
    let moof = bx(b"moof", &bx(b"traf", &traf));
    s.extend(moof);
    s.extend(bx(b"mdat", &[0x21, 0x10, 0x04, 0x60, 0x8C, 0x1C]));
    s
}

/// Ogg-Seite (ohne gültige CRC – der Splitter prüft Aufbau, nicht Inhalt).
pub fn ogg_pages() -> Vec<u8> {
    let mut v = Vec::new();
    for (k, body) in [&b"\x01vorbis\0\0\0\0\x02\x44\xAC\0\0"[..], b"\x03vorbis"]
        .iter()
        .enumerate()
    {
        v.extend_from_slice(b"OggS");
        v.push(0);
        v.push(if k == 0 { 2 } else { 0 });
        v.extend_from_slice(&0u64.to_le_bytes());
        v.extend_from_slice(&1u32.to_le_bytes());
        v.extend_from_slice(&(k as u32).to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.push(1);
        v.push(body.len() as u8);
        v.extend_from_slice(body);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_seeds_are_readable() {
        for inp in skin_files() {
            jam_skin_format::read_skin(&inp.data).unwrap_or_else(|e| panic!("{}: {e}", inp.ext));
        }
        let wrapped = acs5_wrap(&[9, 8], &acs5_payload(&skin()));
        let l = jam_skin_format::read_skin(&wrapped).unwrap();
        assert_eq!(l.skin.format, jam_skin_format::ContainerFormat::Acs5);
        assert_eq!(l.skin.resources.len(), skin().resources.len());
    }
}
