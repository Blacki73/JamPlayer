//! Die Fuzz-Ziele (H1). Jedes Ziel ruft einen Einstieg so auf, wie das Programm es mit einer
//! fremden Datei bzw. Antwort tut, und liefert eine grobe Signatur des Ergebnisses.

use std::fmt::Debug;
use std::path::Path;

use jam_core::TrackId;
use jam_skin_engine::script::{run, HostKind, HostRef, Limits, ScriptHost, Value};
use jam_skin_engine::{ExprContext, ExprValue, Expression, Form};
use jam_skin_format::script::read_program;
use jam_skin_format::script::source::compile_fsxml;

use crate::seeds;
use crate::{class, err_sig, input_path, sig, Input, Target};

/// Alle Dateiendungen der Ziele (für [`crate::read_case`]).
const EXTS: &[&str] = &[
    "bin", "acs5", "acs3", "acs", "xml", "sxml", "bxml", "img", "bmp", "png", "fsx", "pas", "expr",
    "lang", "ini", "mp3", "ape", "wav", "flac", "ogg", "opus", "wv", "tta", "m4a", "ac3", "dts",
    "aiff", "mka", "aac", "dsf", "dff", "mod", "s3m", "xm", "it", "mid", "lrc", "m3u", "m3u8",
    "pls", "xspf", "cue", "aimppl4", "icy", "opml", "rb", "itunes", "ts", "mp4", "oggs", "id3",
    "eac3", "mpc",
];

pub fn known_ext(e: &str) -> &'static str {
    EXTS.iter().copied().find(|x| *x == e).unwrap_or("bin")
}

/// Signatur eines Ergebnisses über seine Debug-Darstellung: Ziffern weg, Zeichenketten nur als
/// Größenklasse – die Struktur zählt, nicht die Werte. Darstellung auf 64 KiB begrenzt.
pub fn shape<T: Debug>(kind: &str, v: &T) -> u64 {
    let s = format!("{v:?}");
    let mut out = String::new();
    let mut in_str = false;
    let mut n = 0usize;
    for c in s.chars().take(1 << 16) {
        if in_str {
            if c == '"' {
                in_str = false;
                out.push_str(&class(n).to_string());
                out.push('"');
            } else {
                n += 1;
            }
        } else if c == '"' {
            in_str = true;
            n = 0;
            out.push('"');
        } else if !c.is_ascii_digit() && !c.is_whitespace() {
            out.push(c);
        }
    }
    sig((kind, out))
}

fn res<T: Debug, E: ToString>(kind: &str, r: &Result<T, E>) -> u64 {
    match r {
        Ok(v) => shape(kind, v),
        Err(e) => err_sig(kind, &e.to_string()),
    }
}

/// Eingabe als Datei mit ihrer Endung schreiben (Ziele, deren Einstieg einen Pfad nimmt).
fn as_file(inp: &Input, work: &Path, target: &str) -> std::path::PathBuf {
    let p = input_path(work, target, inp.ext);
    let _ = std::fs::write(&p, &inp.data);
    p
}

fn text(inp: &Input) -> String {
    String::from_utf8_lossy(&inp.data).into_owned()
}

// ------------------------------------------------------------------ Skin

fn seeds_container(_: &Path) -> Vec<Input> {
    seeds::skin_files()
}

fn run_container(inp: &Input, _: &Path) -> u64 {
    match jam_skin_format::read_skin(&inp.data) {
        Ok(l) => sig((
            "ok",
            l.skin.format,
            class(l.skin.resources.len()),
            class(l.warnings.len()),
        )),
        Err(e) => err_sig("e", &e.to_string()),
    }
}

/// ACS5 unverschleiert: die Mutation trifft Aufbau statt XOR-Strom.
fn seeds_acs5(_: &Path) -> Vec<Input> {
    vec![Input::new(seeds::acs5_payload(&seeds::skin()), "bin")]
}

fn run_acs5(inp: &Input, w: &Path) -> u64 {
    let f = seeds::acs5_wrap(&[5, 9, 2], &inp.data);
    run_container(&Input::new(f, "acs5"), w)
}

/// ACS3/ACS4: erstes Byte wählt die Variante, der Rest ist das unverpackte Archiv.
fn seeds_acs3(_: &Path) -> Vec<Input> {
    let e = seeds::legacy_entries();
    let refs: Vec<(&str, &[u8])> = e.iter().map(|(n, d)| (*n, d.as_slice())).collect();
    let arc = seeds::archive(&refs);
    (0..3u8)
        .map(|v| {
            let mut d = vec![v];
            d.extend_from_slice(&arc);
            Input::new(d, "bin")
        })
        .collect()
}

fn run_acs3(inp: &Input, w: &Path) -> u64 {
    let (v, arc) = inp.data.split_first().unwrap_or((&0, &[]));
    let f = seeds::acs3_wrap(*v, arc);
    run_container(&Input::new(f, "acs3"), w)
}

fn seeds_xml(_: &Path) -> Vec<Input> {
    use jam_skin_format::xml::{write_bxml, write_sxml};
    let f = seeds::main_form();
    let s = seeds::schema();
    vec![
        Input::new(write_sxml(&f).expect("SXML"), "sxml"),
        Input::new(write_bxml(&f).expect("BXML"), "bxml"),
        Input::new(write_sxml(&s).expect("SXML"), "sxml"),
        Input::new(seeds::text_layout(), "xml"),
        Input::new(
            "<?xml version=\"1.0\" encoding=\"windows-1252\"?><!-- k --><a x=\"&amp;&#228;\"><![CDATA[c]]><b/></a>",
            "xml",
        ),
    ]
}

fn run_xml(inp: &Input, _: &Path) -> u64 {
    let a = jam_skin_format::xml::read_any(&inp.data);
    let b = jam_skin_format::xml::read_text_xml(&text(inp));
    sig((res("any", &a), res("text", &b)))
}

fn seeds_image(_: &Path) -> Vec<Input> {
    vec![
        Input::new(seeds::aclimg(4, 3, 2, false), "img"),
        Input::new(seeds::aclimg(5, 4, 1, true), "img"),
        Input::new(seeds::bmp32(3, 2), "bmp"),
        Input::new(seeds::bmp24(5, 3), "bmp"),
    ]
}

fn run_image(inp: &Input, _: &Path) -> u64 {
    let a = match jam_skin_format::image::read_image_with_warnings(&inp.data) {
        Ok((img, w)) => sig((
            "ok",
            img.pixels
                .as_ref()
                .map(|p| (class(p.width as usize), class(p.height as usize))),
            img.layout.is_some(),
            class(w.len()),
        )),
        Err(e) => err_sig("img", &e.to_string()),
    };
    let b = match jam_skin_format::image::decode_bmp(&inp.data) {
        Ok(d) => sig(("bmp", class(d.width as usize), class(d.height as usize))),
        Err(e) => err_sig("bmp", &e.to_string()),
    };
    sig((a, b))
}

fn seeds_png(_: &Path) -> Vec<Input> {
    let mut v = Vec::new();
    for (w, h) in [(1u32, 1u32), (5, 3), (16, 2)] {
        let px: Vec<u8> = (0..w * h * 4).map(|i| (i * 7) as u8).collect();
        v.push(Input::new(
            jam_render::encode_png(w, h, &px).expect("PNG"),
            "png",
        ));
    }
    v
}

fn run_png(inp: &Input, _: &Path) -> u64 {
    match jam_render::decode_png(&inp.data) {
        Ok(i) => sig(("ok", class(i.width as usize), class(i.height as usize))),
        Err(e) => err_sig("png", &e.0),
    }
}

/// Skript-Host ohne Wirkung (Werte: Name, sonst `nil`).
#[derive(Default)]
struct NullHost {
    calls: usize,
}

impl ScriptHost for NullHost {
    fn find_object(&mut self, name: &str) -> Option<HostRef> {
        (!name.is_empty()).then(|| HostRef {
            kind: HostKind::Element,
            name: name.to_owned(),
        })
    }
    fn find_resource(&mut self, name: &str) -> Option<HostRef> {
        (!name.is_empty()).then(|| HostRef {
            kind: HostKind::Resource,
            name: name.to_owned(),
        })
    }
    fn get(&mut self, obj: &HostRef, _prop: &str) -> Result<Value, String> {
        Ok(Value::str(&obj.name))
    }
    fn set(&mut self, _: &HostRef, _: &str, _: &Value) -> Result<(), String> {
        Ok(())
    }
    fn call(&mut self, _: &HostRef, _: &str, _: &[Value]) -> Result<Value, String> {
        self.calls += 1;
        Ok(Value::Nil)
    }
    fn binding_value(&mut self, _: &str, _: &str, _: &str, _: &str) -> Result<Value, String> {
        Ok(Value::Int(1))
    }
    fn config_get(&mut self, _: &str) -> Option<Value> {
        None
    }
    fn config_set(&mut self, _: &str, _: Value) {}
    fn log(&mut self, _: &str) {}
    fn now(&mut self) -> f64 {
        46_373.5
    }
}

const SCRIPT_FN: &str = "function Execute: Variant;\nvar i, n: Integer; s: string; f: Double;\n\
begin\n  n := 0; s := '';\n  for i := 10 downto 1 do\n  begin\n    n := n + i mod 3;\n\
    s := s + Chr(64 + i);\n  end;\n  repeat n := n - 1; until n < 0;\n\
  f := Power(2, 3) / 3 + Sqrt(2.0) - Round(2.5);\n  s := Format('%.2f|%5d|%s', f, n, Copy(s, 2, 3));\n\
  s := FormatFloat('#,##0.0', 12345.67) + IntToStr(Pos('B', s));\n\
  Result := FindObject('lbl').Get('Name') + s;\nend;\n";

fn run_program(p: &jam_skin_format::script::Program) -> u64 {
    let mut h = NullHost::default();
    let limits = Limits {
        max_steps: 20_000,
        max_depth: 64,
    };
    let r = run(p, &mut h, Value::Nil, "Execute", vec![], 7, limits);
    match r {
        Ok(v) => sig(("ok", std::mem::discriminant(&v), class(h.calls))),
        Err(e) => err_sig("run", &e.to_string()),
    }
}

fn seeds_script_src(_: &Path) -> Vec<Input> {
    vec![
        Input::new(SCRIPT_FN, "pas"),
        Input::new(seeds::SCRIPT, "pas"),
        Input::new(
            "function F(x: Integer): Integer; begin if x > 0 then Result := F(x - 1) + 1 else Result := 0; end;\n\
             function Execute: Variant; var r: string; k: Integer; begin k := F(5); \
             r := 'x'; Delete(r, 1, 1); Insert('ab', r, 1); FindObject('o').Set('Visible', True); \
             Result := k + Length(r) + Ord(r[1]); end;\n",
            "pas",
        ),
    ]
}

fn run_script_src(inp: &Input, _: &Path) -> u64 {
    match compile_fsxml(&text(inp)) {
        Ok(bin) => match read_program(&bin) {
            Ok(p) => sig(("prog", run_program(&p))),
            Err(e) => err_sig("read", &e.to_string()),
        },
        Err(e) => err_sig("compile", &e.message),
    }
}

fn seeds_script_bin(_: &Path) -> Vec<Input> {
    seeds_script_src(Path::new(""))
        .into_iter()
        .filter_map(|i| compile_fsxml(&text(&i)).ok())
        .map(|b| Input::new(b, "fsx"))
        .collect()
}

fn run_script_bin(inp: &Input, _: &Path) -> u64 {
    let a = jam_skin_format::script::read_fsxml(&inp.data);
    let b = match read_program(&inp.data) {
        Ok(p) => run_program(&p),
        Err(e) => err_sig("read", &e.to_string()),
    };
    sig((res("fsxml", &a.map(|n| n.children.len())), b))
}

fn seeds_expr(_: &Path) -> Vec<Input> {
    [
        "Value * 2 + 1",
        "(Value + ScrollDelta) / 3 >= CurrentValue",
        "Value <> 0 and not (Value mod 2 = 1)",
        "-Value div 7 - 1.5e3 * (2 - Value)",
        "MinValue + (MaxValue - MinValue) * Value / 100",
    ]
    .iter()
    .map(|s| Input::new(*s, "expr"))
    .collect()
}

fn run_expr(inp: &Input, _: &Path) -> u64 {
    match Expression::parse(&text(inp)) {
        Ok(e) => {
            let mut s = 0u64;
            for v in [
                ExprValue::Int(5),
                ExprValue::Int(0),
                ExprValue::Int(i64::MIN),
                ExprValue::Float(f64::NAN),
                ExprValue::Float(-1e300),
            ] {
                let r = e.eval(&ExprContext::with_value(v));
                s ^= sig(std::mem::discriminant(&r));
            }
            sig(("ok", s))
        }
        Err(e) => err_sig("expr", &e.to_string()),
    }
}

fn seeds_lang(_: &Path) -> Vec<Input> {
    vec![
        Input::new(seeds::language(), "lang"),
        Input::new("[SkinCustoms]\n10=UTF-8 äö\n11=\n=x\n", "lang"),
        Input::new(
            "[Main]\r\nColor=$00FF00\r\nBack=clBtnFace\r\nRGB=255,0,10\r\n[B]\r\nX=1,2,3\r\n",
            "ini",
        ),
    ]
}

fn run_lang(inp: &Input, _: &Path) -> u64 {
    let l = jam_skin_engine::text::parse_language(&inp.data);
    let t = text(inp);
    let ini = jam_skin_format::legacy::Ini::parse(&t);
    let mut colors = 0usize;
    for line in t.lines().take(256) {
        let v = line.split_once('=').map_or(line, |(_, v)| v);
        colors += usize::from(jam_skin_format::migrate::parse_color(v).is_some());
        let _ = jam_skin_engine::resources::parse_attr_color(v);
    }
    sig((class(l.len()), shape("ini", &ini), class(colors)))
}

/// Ganzer Weg eines Skins: lesen, umwandeln, Hauptformular laden, Layout, Zeichnen.
fn seeds_form(_: &Path) -> Vec<Input> {
    vec![Input::new(seeds::acs5_payload(&seeds::skin()), "bin")]
}

fn run_form(inp: &Input, _: &Path) -> u64 {
    let f = seeds::acs5_wrap(&[1], &inp.data);
    let loaded = match jam_skin_format::read_skin(&f) {
        Ok(l) => l,
        Err(e) => return err_sig("read", &e.to_string()),
    };
    let m = match jam_skin_format::migrate::migrate_skin(&loaded.skin) {
        Ok(m) => m,
        Err(e) => return err_sig("migrate", &e.to_string()),
    };
    match Form::load(&m.skin, "AIMPMainForm") {
        Ok(mut form) => {
            form.layout((120, 60));
            if let Some(mut s) = jam_render::Surface::new(120, 60) {
                form.render(&mut s);
            }
            form.layout((7, 300));
            sig(("ok", class(m.warnings.len())))
        }
        Err(e) => err_sig("form", &e.to_string()),
    }
}

// ------------------------------------------------------------------ Tags

fn seeds_id3(_: &Path) -> Vec<Input> {
    vec![
        Input::new(seeds::id3v2(3), "id3"),
        Input::new(seeds::id3v2(4), "id3"),
        Input::new(seeds::id3v2(2), "id3"),
    ]
}

fn run_id3(inp: &Input, _: &Path) -> u64 {
    let d = &inp.data;
    let a = jam_tags::rawid3::parse(d)
        .map(|t| (class(t.item_count() as usize), class(t.pictures().len())));
    let n = jam_tags::rawid3::id3v2_len(d);
    let b = jam_net::id3::tag_len(d);
    let c = jam_net::id3::artist_title(d);
    let e = jam_net::id3::display(d);
    sig((
        a,
        class(n),
        b.map(class),
        c.0.is_some(),
        c.1.is_some(),
        e.is_some(),
    ))
}

fn seeds_ape(_: &Path) -> Vec<Input> {
    let mut with_v1 = seeds::apev2();
    with_v1.extend_from_slice(&seeds::id3v1());
    vec![
        Input::new(seeds::apev2(), "ape"),
        Input::new(with_v1, "ape"),
    ]
}

fn run_ape(inp: &Input, _: &Path) -> u64 {
    let d = &inp.data;
    let a = jam_tags::apefile::parse_ape(d);
    let cover = jam_tags::apefile::cover(&a).is_some();
    let v1 = d
        .len()
        .checked_sub(128)
        .and_then(|k| <&[u8; 128]>::try_from(&d[k..]).ok())
        .map(|b| shape("v1", &jam_tags::apefile::parse_id3v1(b)));
    let mut cur = std::io::Cursor::new(d.as_slice());
    let t = jam_tags::apefile::scan(&mut cur).map(|t| shape("trailer", &t));
    sig((shape("ape", &a), cover, v1, t.ok()))
}

/// Tag-Leser über Dateien (lofty: ID3, Vorbis-Kommentare, MP4, APE, RIFF …; DSD eigen).
fn seeds_tagfile(w: &Path) -> Vec<Input> {
    let mut v = seeds::tag_files();
    v.extend(seeds::encoded_audio(w));
    v.extend(seeds::dsd_files(w));
    v
}

fn run_tagfile(inp: &Input, w: &Path) -> u64 {
    let p = as_file(inp, w, "tagfile");
    let a = jam_tags::fileinfo::read(&p).map(|i| shape("info", &i.tags));
    let b = jam_tags::apefile::read_tags(&p).map(|(x, y)| (x.is_some(), y.is_some()));
    let c = std::fs::File::open(&p)
        .and_then(|mut f| jam_tags::read_riff_info(&mut f))
        .map(|t| class(t.len()));
    let d = match jam_tags::dsd::parse(&p) {
        Ok(f) => sig((
            "dsd",
            jam_tags::dsd::read_tag(&p, &f).is_some(),
            class(usize::from(f.channels)),
        )),
        Err(e) => err_sig("dsd", &e.to_string()),
    };
    sig((res("fi", &a), res("ape", &b), res("riff", &c), d))
}

fn seeds_misc(w: &Path) -> Vec<Input> {
    let mut v = seeds::module_files();
    v.extend(seeds::midi_files());
    v.extend(seeds::elementary_files());
    v.push(Input::new(
        "[ti:Titel]\n[ar:K]\n[offset:+100]\n[00:01.00]Eins\n[00:02.50][00:04.00]Zwei\n[1:00.123]Drei\n",
        "lrc",
    ));
    let _ = w;
    v
}

fn run_misc(inp: &Input, _: &Path) -> u64 {
    use jam_tags::tracker::ModKind;
    let d = &inp.data;
    let kind = match inp.ext {
        "s3m" => ModKind::S3m,
        "xm" => ModKind::Xm,
        "it" => ModKind::It,
        _ => ModKind::Mod,
    };
    let t = jam_tags::tracker::load(kind, d).map(|_| 1u8);
    let m = jam_tags::midi::parse(d).map(|s| (s.format, class(s.events.len())));
    let e = jam_tags::elementary::scan(d).map(|s| (s.kind, class(s.frames.len())));
    let a = jam_tags::elementary::parse_ac3(d).is_some();
    let b = jam_tags::elementary::parse_dts(d).is_some();
    let l = jam_tags::lrc::parse(&text(inp));
    sig((
        res("trk", &t),
        res("mid", &m),
        e.map(|x| shape("es", &x)),
        a,
        b,
        class(l.times.len()),
    ))
}

// ------------------------------------------------------------------ Playlists

fn seeds_playlist(_: &Path) -> Vec<Input> {
    seeds::playlists()
}

fn run_playlist(inp: &Input, _: &Path) -> u64 {
    use jam_playlist::formats::{aimppl, parse, Format};
    let base = Path::new("/nonexistent-jam-fuzz/list");
    let text = jam_playlist::text::decode(&inp.data, encoding_rs::WINDOWS_1252);
    let format = match inp.ext {
        "m3u8" => Format::M3u8,
        "pls" => Format::Pls,
        "xspf" => Format::Xspf,
        "cue" => Format::Cue,
        "aimppl4" => Format::Aimppl4,
        _ => Format::M3u,
    };
    let r = if format == Format::Aimppl4 {
        let p = aimppl::parse(&text, base);
        sig(("ai", class(p.entries.len()), p.cursor.is_some()))
    } else {
        res("pl", &parse(format, &text, base).map(|e| class(e.len())))
    };
    let t = jam_playlist::formats::cue::parse_time(&text).is_some();
    sig((r, t))
}

// ------------------------------------------------------------------ Netz

fn seeds_icy(_: &Path) -> Vec<Input> {
    seeds::icy_blocks()
}

fn run_icy(inp: &Input, _: &Path) -> u64 {
    let m = jam_net::icy::parse_meta(&inp.data);
    let s = m
        .title
        .as_deref()
        .map(jam_net::icy::split_title)
        .map(|(a, b)| (a.is_some(), b.is_some()));
    sig((m.title.is_some(), m.url.is_some(), s))
}

fn seeds_hls(_: &Path) -> Vec<Input> {
    seeds::hls_lists()
}

fn run_hls(inp: &Input, _: &Path) -> u64 {
    use jam_net::hls::{self, Playlist};
    let base = jam_net::url::Url::parse("http://127.0.0.1:8000/a/b/list.m3u8").expect("URL");
    let t = text(inp);
    let is = hls::is_hls(&t);
    let r = match hls::parse(&t, &base) {
        Some(Playlist::Master(v)) => {
            let c = hls::choose(&v, Some(100_000)).is_some();
            sig(("master", class(v.len()), c))
        }
        Some(Playlist::Media(m)) => {
            let k = hls::start_index(&m);
            sig((
                "media",
                class(m.segments.len()),
                k <= m.segments.len(),
                m.ended,
            ))
        }
        None => sig("none"),
    };
    let iv = t.lines().take(64).filter_map(hls::parse_iv).count();
    sig((is, r, class(iv)))
}

fn seeds_feed(_: &Path) -> Vec<Input> {
    seeds::feeds()
}

fn run_feed(inp: &Input, _: &Path) -> u64 {
    use jam_net::podcast::feed;
    let r = feed::parse(&inp.data, "http://127.0.0.1/feed/");
    let t = text(inp);
    let mut x = 0usize;
    for line in t.lines().take(64) {
        x += usize::from(feed::parse_date(line).is_some());
        x += usize::from(feed::parse_duration(line).is_some());
    }
    let head: String = t.chars().take(4096).collect();
    let p = feed::plain_text(&head).len();
    sig((
        res("feed", &r.map(|f| class(f.episodes.len()))),
        class(x),
        class(p),
    ))
}

fn seeds_opml(_: &Path) -> Vec<Input> {
    seeds::opml()
}

fn run_opml(inp: &Input, _: &Path) -> u64 {
    res(
        "opml",
        &jam_net::podcast::opml::import(&inp.data).map(|v| class(v.len())),
    )
}

fn seeds_json(_: &Path) -> Vec<Input> {
    seeds::json_docs()
}

fn run_json(inp: &Input, _: &Path) -> u64 {
    let a = jam_net::radiobrowser::parse_stations(&inp.data).map(|v| {
        let n = v
            .iter()
            .map(|s| s.tag_list().len() + s.play_url().len())
            .sum();
        (class(v.len()), class(n))
    });
    let a = match a {
        Ok(v) => sig(("rb", v)),
        Err(e) => err_sig("rb", &format!("{e:?}")),
    };
    let b = jam_net::podcast::search::parse_itunes(&inp.data).map(|v| class(v.len()));
    sig((a, res("it", &b)))
}

fn seeds_stream(_: &Path) -> Vec<Input> {
    vec![
        Input::new(seeds::ts_stream(), "ts"),
        Input::new(seeds::fmp4_stream(), "mp4"),
        Input::new(seeds::ogg_pages(), "oggs"),
    ]
}

/// Datenströme beim Radio/HLS: MPEG-TS-Demuxer, fMP4 → ADTS, Ogg-Seiten.
fn run_stream(inp: &Input, _: &Path) -> u64 {
    let d = &inp.data;
    let mut dm = jam_net::ts::Demuxer::default();
    let mut out = Vec::new();
    let mut meta = Vec::new();
    // in zwei Stücken (Paketgrenzen über Aufrufe hinweg)
    let cut = d.len() / 3;
    dm.push(&d[..cut], &mut out, &mut meta);
    dm.push(&d[cut..], &mut out, &mut meta);
    dm.finish(&mut meta);
    let ts = (jam_net::ts::is_ts(d), class(out.len()), class(meta.len()));
    let f = match jam_net::fmp4::parse_init(d) {
        Ok(init) => {
            let mut o = Vec::new();
            res("adts", &jam_net::fmp4::to_adts(&init, d, &mut o).map(class))
        }
        Err(e) => err_sig("init", &e),
    };
    let asc = jam_net::fmp4::parse_asc(&d[..d.len().min(8)]).is_ok();
    let mut sp = jam_net::ogg::Splitter::default();
    let mut h = jam_net::ogg::Headers::default();
    let mut pages = sp.feed(&d[..cut]);
    pages.extend(sp.feed(&d[cut..]));
    let hp = pages.iter().filter(|p| h.observe(p)).count();
    for p in &pages {
        let _ = (p.bos(), p.granule());
    }
    sig((
        ts,
        f,
        asc,
        class(pages.len()),
        class(hp),
        jam_net::fmp4::is_fmp4(d),
    ))
}

// ------------------------------------------------------------------ Decoder

fn seeds_decoder(w: &Path) -> Vec<Input> {
    let mut v = seeds::encoded_audio(w);
    v.extend(seeds::dsd_files(w));
    v.extend(seeds::module_files());
    v.extend(seeds::elementary_files());
    v
}

/// Einstieg der Decoder (F2/F3): Datei öffnen, dekodieren (begrenzt), springen.
fn run_decoder(inp: &Input, w: &Path) -> u64 {
    let p = as_file(inp, w, "decoder");
    match jam_audio::decoder::FileDecoder::open(&p, TrackId(1)) {
        Ok((mut dec, _info)) => {
            let mut buf = Vec::new();
            let mut total = 0usize;
            let mut rounds = 0;
            let mut err = None;
            while rounds < 64 && total < 1 << 20 {
                buf.clear();
                match dec.decode_next(&mut buf) {
                    Ok(true) => total += buf.len(),
                    Ok(false) => break,
                    Err(e) => {
                        err = Some(err_sig("dec", &e.to_string()));
                        break;
                    }
                }
                rounds += 1;
            }
            let s = dec.seek(std::time::Duration::from_millis(50)).is_ok();
            buf.clear();
            let _ = dec.decode_next(&mut buf);
            let spec = dec.spec();
            sig(("ok", class(total), err, s, shape("spec", &spec)))
        }
        Err(e) => err_sig("open", &e.to_string()),
    }
}

// ------------------------------------------------------------------ Liste

const XML_DICT: &[&[u8]] = &[
    b"<",
    b">",
    b"</",
    b"/>",
    b"=\"",
    b"\"",
    b"&amp;",
    b"&#",
    b"<![CDATA[",
    b"]]>",
    b"<?xml ",
    b"encoding=\"",
    b"<!--",
    b"-->",
    b"<!DOCTYPE",
    b"\xEF\xBB\xBF",
    b"xmlns:",
];
const M3U_DICT: &[&[u8]] = &[
    b"#EXTM3U\n",
    b"#EXTINF:",
    b"#EXT-X-",
    b"STREAM-INF:",
    b"BANDWIDTH=",
    b"KEY:METHOD=AES-128",
    b"IV=0x",
    b"URI=\"",
    b"TARGETDURATION:",
    b"MEDIA-SEQUENCE:",
    b"ENDLIST",
    b"MAP:",
    b",",
    b"\n",
    b"\r\n",
    b"http://",
    b"file://",
    b"%",
    b"../",
    b"FILE \"",
    b"TRACK ",
    b"INDEX 01 ",
    b"[playlist]",
    b"File1=",
    b"Length1=",
    b"inf",
    b"1e999",
    b"NaN",
    b"-0",
    b"#-----CONTENT-----#",
    b"|",
    b"Z:\\",
];
const PAS_DICT: &[&[u8]] = &[
    b"begin ",
    b" end;",
    b"if ",
    b" then ",
    b" else ",
    b"for ",
    b" to ",
    b" do ",
    b"while ",
    b"repeat ",
    b" until ",
    b"case ",
    b" of ",
    b"try ",
    b" except ",
    b" finally ",
    b":=",
    b";",
    b"(",
    b")",
    b"[",
    b"]",
    b"'",
    b"function ",
    b"procedure ",
    b"var ",
    b"const ",
    b"Result",
    b"array of ",
    b"Integer",
    b"string",
    b"div",
    b"mod",
    b"shl",
    b"shr",
    b" and ",
    b" not ",
    b"Copy(",
    b"Format(",
    b"StrToInt(",
    b"Chr(",
    b"Power(",
    b"with ",
    b".Get(",
    b"#13",
    b"$FF",
];
const EXPR_DICT: &[&[u8]] = &[
    b"Value",
    b"ScrollDelta",
    b"CurrentValue",
    b"MinValue",
    b"MaxValue",
    b"(",
    b")",
    b"+",
    b"-",
    b"*",
    b"/",
    b" div ",
    b" mod ",
    b" and ",
    b" or ",
    b" not ",
    b"=",
    b"<>",
    b">=",
    b"<",
    b"1e308",
    b"9223372036854775807",
    b".",
    b"$",
];
const ICY_DICT: &[&[u8]] = &[
    b"StreamTitle='",
    b"StreamUrl='",
    b"';",
    b"''",
    b"\\'",
    b"\0",
];
const JSON_DICT: &[&[u8]] = &[
    b"{",
    b"}",
    b"[",
    b"]",
    b"\"",
    b":",
    b",",
    b"null",
    b"true",
    b"1e999",
    b"\\u",
    b"\"results\"",
    b"\"stationuuid\"",
    b"\"url_resolved\"",
    b"\"tags\"",
    b"\"feedUrl\"",
    b"\"bitrate\"",
];
const LANG_DICT: &[&[u8]] = &[
    b"[SkinCustoms]",
    b"\r\n",
    b"=",
    b"$",
    b"cl",
    b",",
    b"\xFF\xFE",
];

pub static TARGETS: &[Target] = &[
    Target {
        name: "skin-container",
        about: "Skin-Container ACS2/3/4/5 roh (read_skin)",
        seeds: seeds_container,
        run: run_container,
        dict: &[b"ACS5", b"ACS4", b"ACS3", b"ACSP"],
    },
    Target {
        name: "skin-acs5",
        about: "ACS5-Nutzdaten unverschleiert (Ressourcentabelle, zlib)",
        seeds: seeds_acs5,
        run: run_acs5,
        dict: &[],
    },
    Target {
        name: "skin-acs34",
        about: "ACS3 A/B, ACS4: Archiv unverpackt (Info, Archivtabelle)",
        seeds: seeds_acs3,
        run: run_acs3,
        dict: &[],
    },
    Target {
        name: "skin-xml",
        about: "Skin-XML: SXML, BXML, Text-XML (read_any, read_text_xml)",
        seeds: seeds_xml,
        run: run_xml,
        dict: XML_DICT,
    },
    Target {
        name: "skin-image",
        about: "Skin-Bilder: ACLIMG32, ASEIMG32/MySknImg, BMP",
        seeds: seeds_image,
        run: run_image,
        dict: &[
            b"bits", b"bitz", b"layt", b"draw", b"fram", b"ifam", b"XDPI", b"BM",
        ],
    },
    Target {
        name: "png",
        about: "PNG-Leser (Cover, Logos, Symbole)",
        seeds: seeds_png,
        run: run_png,
        dict: &[b"IHDR", b"IDAT", b"IEND", b"PLTE", b"tRNS"],
    },
    Target {
        name: "script-src",
        about: "Skript-Quelltext: Parser, FSXMLBIN, Interpreter (begrenzt)",
        seeds: seeds_script_src,
        run: run_script_src,
        dict: PAS_DICT,
    },
    Target {
        name: "script-bin",
        about: "FSXMLBIN-Leser und Interpreter (begrenzt)",
        seeds: seeds_script_bin,
        run: run_script_bin,
        dict: &[],
    },
    Target {
        name: "skin-expr",
        about: "Ausdrücke der Bindungen (Expression::parse/eval)",
        seeds: seeds_expr,
        run: run_expr,
        dict: EXPR_DICT,
    },
    Target {
        name: "skin-lang",
        about: "Sprachdateien, INI alter Skins, Farbangaben",
        seeds: seeds_lang,
        run: run_lang,
        dict: LANG_DICT,
    },
    Target {
        name: "skin-form",
        about: "Skin lesen, umwandeln, Formular laden, Layout, Zeichnen",
        seeds: seeds_form,
        run: run_form,
        dict: XML_DICT,
    },
    Target {
        name: "tags-id3",
        about: "ID3v2-Leser (Bibliothek und Radio)",
        seeds: seeds_id3,
        run: run_id3,
        dict: &[
            b"TIT2",
            b"TXXX",
            b"APIC",
            b"COMM",
            b"USLT",
            b"\xFF\xFE",
            b"ID3",
        ],
    },
    Target {
        name: "tags-ape",
        about: "APEv2- und ID3v1-Leser",
        seeds: seeds_ape,
        run: run_ape,
        dict: &[b"APETAGEX", b"TAG", b"Cover Art (Front)"],
    },
    Target {
        name: "tags-file",
        about: "Tags über Dateien: ID3, Vorbis, MP4, APE, RIFF, DSD",
        seeds: seeds_tagfile,
        run: run_tagfile,
        dict: &[],
    },
    Target {
        name: "tags-misc",
        about: "Tracker, MIDI, AC-3/DTS-Rahmen, LRC",
        seeds: seeds_misc,
        run: run_misc,
        dict: &[
            b"M.K.",
            b"SCRM",
            b"MThd",
            b"MTrk",
            b"IMPM",
            b"Extended Module: ",
            b"[00:",
        ],
    },
    Target {
        name: "playlist",
        about: "Playlists: M3U/M3U8, PLS, XSPF, CUE, AIMPPL4",
        seeds: seeds_playlist,
        run: run_playlist,
        dict: M3U_DICT,
    },
    Target {
        name: "net-icy",
        about: "ICY-Metadaten",
        seeds: seeds_icy,
        run: run_icy,
        dict: ICY_DICT,
    },
    Target {
        name: "net-hls",
        about: "HLS-Listen (Master, Media)",
        seeds: seeds_hls,
        run: run_hls,
        dict: M3U_DICT,
    },
    Target {
        name: "net-feed",
        about: "Podcast-Feeds RSS/Atom",
        seeds: seeds_feed,
        run: run_feed,
        dict: XML_DICT,
    },
    Target {
        name: "net-opml",
        about: "OPML-Import",
        seeds: seeds_opml,
        run: run_opml,
        dict: XML_DICT,
    },
    Target {
        name: "net-json",
        about: "Radio-Browser- und iTunes-JSON",
        seeds: seeds_json,
        run: run_json,
        dict: JSON_DICT,
    },
    Target {
        name: "net-stream",
        about: "MPEG-TS-Demuxer, fMP4 → ADTS, Ogg-Seiten",
        seeds: seeds_stream,
        run: run_stream,
        dict: &[
            b"\x47", b"moof", b"traf", b"trun", b"mdat", b"OggS", b"esds",
        ],
    },
    Target {
        name: "decoder",
        about: "Decoder-Einstieg (F2/F3-Formate): öffnen, dekodieren, springen",
        seeds: seeds_decoder,
        run: run_decoder,
        dict: &[],
    },
];

pub fn find(name: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.name == name)
}

/// Startdateien eines Ziels unverändert durchlaufen (Test ohne Zufall).
pub fn run_seeds(t: &Target, work: &Path) -> usize {
    let s = (t.seeds)(work);
    for inp in &s {
        let _ = (t.run)(inp, work);
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alle Ziele: Startdateien vorhanden und ohne Panik lesbar; Namen eindeutig.
    #[test]
    fn all_seeds_run() {
        let work = std::env::temp_dir().join(format!("jam-fuzz-test-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let mut names = std::collections::HashSet::new();
        for t in TARGETS {
            assert!(names.insert(t.name), "{}", t.name);
            let n = run_seeds(t, &work);
            assert!(n > 0, "{}: keine Startdateien", t.name);
        }
        let _ = std::fs::remove_dir_all(&work);
    }

    /// Regressionskorpus (H1): jeder Fund liegt als `<ziel>-<art>-<kennung>.case` unter
    /// `testdata/own/fuzz/` (selbst erzeugt: Mutation eigener Startdateien) und darf keine
    /// Panik mehr nach außen geben (BUG-046 bis BUG-052).
    #[test]
    fn findings_do_not_panic() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/own/fuzz");
        let work = std::env::temp_dir().join(format!("jam-fuzz-reg-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let mut n = 0;
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().and_then(|e| e.to_str()) != Some("case") {
                continue;
            }
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let t = TARGETS
                .iter()
                .filter(|t| name.starts_with(&format!("{}-", t.name)))
                .max_by_key(|t| t.name.len())
                .unwrap_or_else(|| panic!("{name}: kein Ziel"));
            let input = crate::read_case(&p).unwrap();
            let r = std::panic::catch_unwind(|| (t.run)(&input, &work));
            assert!(r.is_ok(), "{name}: Panik");
            n += 1;
        }
        assert!(n >= 9, "nur {n} Fälle");
        let _ = std::fs::remove_dir_all(&work);
    }

    #[test]
    fn script_seeds_compile() {
        for i in seeds_script_src(Path::new("")) {
            compile_fsxml(&text(&i)).unwrap_or_else(|e| panic!("{e:?}"));
        }
    }
}
