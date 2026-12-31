//! N13: Diagnose für Skins (`jam-theme layout`, `jam-theme res`).
//!
//! Beide Befehle geben Text aus, eine Zeile je Element bzw. Angabe, in Baumreihenfolge; die
//! Zeilen sind zum Kopieren in die Spec gedacht (Ist-Werte aus Skins, die das
//! Implementierungs-Team nicht sieht).
//!
//! - [`layout_report`]: jedes Layout-Element und Steuerelement eines Formulars mit Pfad,
//!   Klasse, Rechteck, Sichtbarkeit (mit Grund), errechneter Mindestgröße und Anordnung.
//!   Zustand wie beim Start des Players: Ruhewerte (gestoppt, ohne Titel), Formularskript
//!   und Zähler laufen beim Layout, danach Timer bis [`SETTLE_MS`].
//! - [`res_report`]: Kette einer Verzeichnis-ID (`link` bis zum Bild), Verweise darauf in
//!   den Layouts, Bildsatz und dpi-Varianten, Bilddaten und die Zeichenregel je Einzelbild.

use std::fmt::Write as _;

use jam_render::FillMode;
use jam_skin_engine::{
    draw_rule, load_schema, Alignment, DrawMethod, FillAxis, Form, FormLoader, HiddenReason,
    LayoutDirection, NodeKind, ResourceClass, Resources, TextureRef,
};
use jam_skin_format::image::{read_image, Orientation, SkinImage, StretchMode};
use jam_skin_format::xml::{read_any, Element, ImageSet};
use jam_skin_format::{ResourceKind, Skin};

/// Zeit (ms seit dem Laden), bis zu der Timer und Verzögerer laufen gelassen werden.
pub const SETTLE_MS: u64 = 2000;

/// Höchstzahl der Zeittakt-Schritte bis [`SETTLE_MS`].
const SETTLE_STEPS: usize = 200;

fn alignment_name(a: Alignment) -> &'static str {
    match a {
        Alignment::Top => "laTop",
        Alignment::Bottom => "laBottom",
        Alignment::Left => "laLeft",
        Alignment::Right => "laRight",
        Alignment::Client => "laClient",
    }
}

fn reason_name(r: HiddenReason) -> &'static str {
    match r {
        HiddenReason::Parent => "Eltern",
        HiddenReason::AutoHide => "AutoHide",
        HiddenReason::Binding => "Bindung",
        HiddenReason::Override => "gesetzt",
        HiddenReason::Property => "Eigenschaft",
        HiddenReason::TabbedPage => "Seite",
        HiddenReason::Scrollbar => "Bildlauf",
    }
}

fn quad(v: [i32; 4]) -> String {
    format!("{},{},{},{}", v[0], v[1], v[2], v[3])
}

/// N14 (`--playing`): eigener Testtitel, spielend bei 25 % (Jam Test Band – Morning Light,
/// Album „First Album“, WAV 44,1 kHz, 16 bit, Stereo, 4:00).
pub fn playing_state() -> jam_skin_engine::PlaybackState {
    jam_skin_engine::PlaybackState {
        status: jam_skin_engine::PlayStatus::Playing,
        position_ms: 60_000,
        track: Some(jam_skin_engine::TrackData {
            path: "/own/audio/01 Morning Light.wav".into(),
            title: Some("Morning Light".into()),
            artist: Some("Jam Test Band".into()),
            album: Some("First Album".into()),
            duration_ms: 240_000,
            sample_rate: 44_100,
            channels: 2,
            bit_depth: Some(16),
            file_size: 42_336_044,
            ..jam_skin_engine::TrackData::default()
        }),
        ..jam_skin_engine::PlaybackState::default()
    }
}

/// Lädt das Formular `form` wie der Player (mit eingebetteten Formularen), ordnet es in
/// `size` (Vorgabe: Anfangsgröße) an und lässt die Timer bis [`SETTLE_MS`] laufen;
/// `playing`: mit [`playing_state`] statt der Ruhewerte.
pub fn settled_form(
    skin: &Skin,
    form: &str,
    size: Option<(u32, u32)>,
    playing: bool,
) -> Result<Form, String> {
    settled_form_with(skin, form, size, playing, &[])
}

/// Wie [`settled_form`]; `counters`: Positionen von Zählern des Skins vor dem ersten Layout
/// (BUG-137, `--counter ThemeSettingLayout=1`), wie gespeichert – ihre Skripte laufen dann
/// beim Layout mit diesem Wert.
pub fn settled_form_with(
    skin: &Skin,
    form: &str,
    size: Option<(u32, u32)>,
    playing: bool,
    counters: &[(String, i64)],
) -> Result<Form, String> {
    let mut loader = FormLoader::new(skin);
    let mut f = loader.load(form).map_err(|e| format!("{form}: {e}"))?;
    if playing {
        f.set_pin_source(std::sync::Arc::new(playing_state().pin_source()));
    }
    if !counters.is_empty() {
        f.apply_shared_changes(&jam_skin_engine::SharedChanges {
            counters: counters.to_vec(),
            ..jam_skin_engine::SharedChanges::default()
        });
    }
    let size = size.unwrap_or_else(|| f.initial_size());
    f.layout(size);
    for _ in 0..SETTLE_STEPS {
        match f.next_wakeup() {
            Some(t) if t <= SETTLE_MS && t > f.clock_ms() => {
                f.advance_clock(t);
            }
            _ => break,
        }
    }
    f.advance_clock(SETTLE_MS);
    f.layout(size);
    Ok(f)
}

/// `jam-theme layout`: eine Zeile je Element des Formulars `form` (Baumreihenfolge);
/// `pct` ≠ 100 ergänzt die Gerätepixel.
pub fn layout_report(
    skin: &Skin,
    form: &str,
    size: Option<(u32, u32)>,
    pct: u16,
) -> Result<String, String> {
    layout_report_with(skin, form, size, pct, false)
}

/// Wie [`layout_report`]; `playing` (`--playing`): Zustand mit [`playing_state`].
pub fn layout_report_with(
    skin: &Skin,
    form: &str,
    size: Option<(u32, u32)>,
    pct: u16,
    playing: bool,
) -> Result<String, String> {
    layout_report_counters(skin, form, size, pct, playing, &[])
}

/// Wie [`layout_report_with`]; `counters` wie bei [`settled_form_with`]. Per Skript
/// abgedockte Formulare folgen am Ende in der Größe ihres eigenen Fensters
/// (`(abgedockt)/[Formular]/…`, Kopfzeile `# Fenster …`).
pub fn layout_report_counters(
    skin: &Skin,
    form: &str,
    size: Option<(u32, u32)>,
    pct: u16,
    playing: bool,
    counters: &[(String, i64)],
) -> Result<String, String> {
    let mut f = settled_form_with(skin, form, size, playing, counters)?;
    let undocked: Vec<String> = f
        .undocked_form_names()
        .into_iter()
        .map(str::to_owned)
        .collect();
    // BUG-137 Teil 2: in der Größe des eigenen Fensters wie im Player (Dock-Bereich +
    // ContentExtends, mindestens die Mindestgröße)
    let mut windows = Vec::new();
    for n in &undocked {
        let ws = f.undocked_window_size(n);
        if let Some(d) = f.undocked_form_mut(n) {
            let s = ws.unwrap_or_else(|| d.initial_size());
            d.layout(s);
            windows.push((d.name().to_owned(), s));
        }
    }
    let size = size.unwrap_or_else(|| f.initial_size());
    let mut out = String::new();
    let min = f.min_size();
    let _ = writeln!(
        out,
        "# Formular {} {}x{} (Mindestgröße {}x{}), Skalierung {pct} %, {}, Uhr {} ms",
        f.name(),
        size.0,
        size.1,
        min.0,
        min.1,
        if playing {
            "Wiedergabe (Testtitel, 1:00 von 4:00)"
        } else {
            "Ruhezustand"
        },
        f.clock_ms()
    );
    let _ = writeln!(
        out,
        "# Pfad | Klasse | x,y,B,H | sichtbar | min B,H (Steuerelemente: PlaceInfo-Größe) | Anordnung"
    );
    for (n, v) in counters {
        let _ = writeln!(out, "# Zähler {n} = {v} (vorgegeben)");
    }
    for (n, (w, h)) in &windows {
        let _ = writeln!(out, "# Fenster {n} {w}x{h} (abgedockt, eigenes Fenster)");
    }
    write_nodes(&f, "", pct, &mut out);
    for n in &undocked {
        if let Some(d) = f.undocked_form(n) {
            write_nodes(d, &format!("(abgedockt)/[{}]", d.name()), pct, &mut out);
        }
    }
    write_providers(&f, &mut out);
    Ok(out)
}

fn value_text(v: Option<jam_skin_engine::ExprValue>) -> String {
    match v {
        None => "-".into(),
        Some(jam_skin_engine::ExprValue::Int(i)) => i.to_string(),
        Some(jam_skin_engine::ExprValue::Float(x)) => format!("{x:.3}"),
        Some(jam_skin_engine::ExprValue::Text(t)) => format!("„{t}“"),
    }
}

/// N14: Provider des Formulars (Schema) mit Klasse, Eingängen (Quelle = Wert) und `Result`.
fn write_providers(f: &Form, out: &mut String) {
    for p in f.providers().iter() {
        let inputs: Vec<String> = p
            .inputs
            .iter()
            .map(|b| {
                format!(
                    "{} <- {}.{}{} = {}",
                    b.target_pin,
                    b.source,
                    b.source_pin,
                    b.expression
                        .as_ref()
                        .map(|e| format!(" [{}]", e.source()))
                        .unwrap_or_default()
                        + &b.text_format
                            .as_ref()
                            .map(|t| format!(" TextFormat {t}"))
                            .unwrap_or_default(),
                    value_text(f.pin_value(&b.source, &b.source_pin))
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "Provider {} | {} | {} | Result = {}",
            p.name,
            p.class,
            if inputs.is_empty() {
                "-".to_owned()
            } else {
                inputs.join(" & ")
            },
            value_text(f.pin_value(&p.name, "Result"))
        );
    }
}

fn write_nodes(f: &Form, prefix: &str, pct: u16, out: &mut String) {
    let nodes = f.nodes();
    let mut paths: Vec<String> = Vec::with_capacity(nodes.len());
    for (i, n) in nodes.iter().enumerate() {
        let seg = n.name.clone().unwrap_or_else(|| format!("#{i}"));
        // Wurzel ohne Namen: Formularname (eingebettet: der Pfad des Dock-Bereichs mit
        // `[Formular]`)
        let path = match n.parent {
            Some(p) => format!("{}/{seg}", paths[p]),
            None if n.name.is_none() && prefix.is_empty() => f.name().to_owned(),
            None if n.name.is_none() => prefix.to_owned(),
            None if prefix.is_empty() => seg,
            None => format!("{prefix}/{seg}"),
        };
        let r = n.rect;
        let mut line = format!(
            "{path} | {} | {},{},{},{}",
            if n.class_or_link().is_empty() {
                "-"
            } else {
                n.class_or_link()
            },
            r.x,
            r.y,
            r.w,
            r.h
        );
        if pct != 100 {
            let d = |v: i32| (i64::from(v) * i64::from(pct) + 50).div_euclid(100);
            let _ = write!(line, " (Gerät {},{},{},{})", d(r.x), d(r.y), d(r.w), d(r.h));
        }
        match f.hidden_reason(i) {
            None => line.push_str(" | ja"),
            Some(reason) => {
                let _ = write!(line, " | nein ({})", reason_name(reason));
            }
        }
        let vis: Vec<String> = n
            .bindings
            .iter()
            .filter(|b| b.target_pin.eq_ignore_ascii_case("Visibility"))
            .map(|b| match &b.expression {
                Some(e) => format!("{}.{} [{}]", b.source, b.source_pin, e.source()),
                None => format!("{}.{}", b.source, b.source_pin),
            })
            .collect();
        match n.kind {
            NodeKind::Background => {
                let (pw, ph) = f.preferred_size(i);
                let bg = n.background.unwrap_or_default();
                let _ = write!(
                    line,
                    " | {pw},{ph} | {} {}",
                    alignment_name(bg.alignment),
                    bg.level
                );
                if bg.margins != [0; 4] {
                    let _ = write!(line, " Ränder {}", quad(bg.margins));
                }
                if let Some((w, h)) = bg.size_min {
                    let _ = write!(line, " SizeMinimal {w},{h}");
                }
                if let Some((w, h)) = bg.size_max {
                    let _ = write!(line, " SizeMaximal {w},{h}");
                }
                match bg.direction {
                    LayoutDirection::Default => {}
                    LayoutDirection::Horizontal => line.push_str(" ldHorizontal"),
                    LayoutDirection::Vertical => line.push_str(" ldVertical"),
                }
                if bg.auto_hide {
                    let _ = write!(line, " AutoHide {}", bg.auto_hide_threshold);
                }
                if bg.auto_width || bg.auto_height {
                    let _ = write!(
                        line,
                        " AutoSize {}{}",
                        if bg.auto_width { "B" } else { "" },
                        if bg.auto_height { "H" } else { "" }
                    );
                }
                // angegeben (`AllowResizeBy…` = False) und wirksam (BUG-126: eine 0 in
                // `SizeMaximal` lässt die Richtung frei)
                if !bg.allow_width || !bg.allow_height {
                    let _ = write!(
                        line,
                        " AllowResizeBy=False {}{}",
                        if bg.allow_width { "" } else { "B" },
                        if bg.allow_height { "" } else { "H" }
                    );
                }
                if !bg.grows_width() || !bg.grows_height() {
                    let _ = write!(
                        line,
                        " fest {}{}",
                        if bg.grows_width() { "" } else { "B" },
                        if bg.grows_height() { "" } else { "H" }
                    );
                }
            }
            NodeKind::Control => {
                let p = n.place.unwrap_or_default();
                let a: String = ["L", "O", "R", "U"]
                    .iter()
                    .zip(p.anchors)
                    .filter(|(_, on)| *on)
                    .map(|(s, _)| *s)
                    .collect();
                let _ = write!(
                    line,
                    " | {},{} | PlaceInfo Anker {} Ränder {}",
                    p.size.0,
                    p.size.1,
                    if a.is_empty() { "-" } else { &a },
                    quad(p.margins)
                );
            }
        }
        if !vis.is_empty() {
            let _ = write!(line, " | Visibility {}", vis.join(" & "));
        }
        // BUG-138: Ereignis-Handler (`OnClick` = `ThemeClickHandler` …) und `Tag`
        let events: Vec<String> = n
            .properties
            .iter()
            .filter_map(|p| {
                let name = p.get_attr("name")?;
                let v = p.get_attr("value")?.trim();
                (name.len() > 2 && name[..2].eq_ignore_ascii_case("On") && !v.is_empty())
                    .then(|| format!("{name}={v}"))
            })
            .chain(
                n.properties
                    .iter()
                    .find(|p| {
                        p.get_attr("name")
                            .is_some_and(|x| x.eq_ignore_ascii_case("Tag"))
                    })
                    .and_then(|p| p.get_attr("value"))
                    .map(|v| format!("Tag={}", v.trim())),
            )
            .collect();
        if !events.is_empty() {
            let _ = write!(line, " | Ereignisse {}", events.join(" "));
        }
        // N14: übrige Bindungen mit dem aktuellen Wert der Quelle (vor dem Ausdruck)
        let other: Vec<String> = n
            .bindings
            .iter()
            .filter(|b| !b.target_pin.eq_ignore_ascii_case("Visibility"))
            .map(|b| {
                format!(
                    "{} <- {}.{}{} = {}",
                    b.target_pin,
                    b.source,
                    b.source_pin,
                    b.expression
                        .as_ref()
                        .map(|e| format!(" [{}]", e.source()))
                        .unwrap_or_default()
                        + &b.text_format
                            .as_ref()
                            .map(|t| format!(" TextFormat {t}"))
                            .unwrap_or_default(),
                    value_text(f.pin_value(&b.source, &b.source_pin))
                )
            })
            .collect();
        if !other.is_empty() {
            let _ = write!(line, " | Bindungen {}", other.join(" & "));
        }
        out.push_str(&line);
        out.push('\n');
        if let Some(d) = f.docked_form(i) {
            write_nodes(d, &format!("{path}/[{}]", d.name()), pct, out);
        }
        paths.push(path);
    }
}

// ---------------------------------------------------------------------------- res

fn attrs_text(attrs: &[(String, String)]) -> String {
    attrs
        .iter()
        .filter(|(k, _)| k != "name")
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Attribute an der Referenz, die das Zeichnen beeinflussen (Reihenfolge fest).
const REF_ATTRS: [&str; 5] = [
    "AllowColoration",
    "Scalable",
    "ColorMode",
    "ColorID",
    "HitTestMode",
];

fn stretch_name(s: Option<StretchMode>) -> String {
    match s {
        None => "Strecken (ohne draw)".into(),
        Some(StretchMode::Stretch) => "Strecken".into(),
        Some(StretchMode::Tile) => "Kacheln".into(),
        Some(StretchMode::Center) => "Center".into(),
        Some(StretchMode::Other(b)) => format!("anders ({b}) → Strecken"),
    }
}

fn fill_name(m: FillMode) -> &'static str {
    match m {
        FillMode::Stretch => "Strecken",
        FillMode::Tile => "Kacheln",
        FillMode::Center => "Center",
    }
}

fn method_name(m: DrawMethod) -> String {
    match m {
        DrawMethod::Color => "Farbfläche (einfarbig, ifam X = Y)".into(),
        DrawMethod::TileAreas => "Tile Areas".into(),
        DrawMethod::NineSlice(f) => format!("9-Slice ({})", fill_name(f)),
        DrawMethod::Whole(f) => format!("ganzes Einzelbild ({})", fill_name(f)),
    }
}

/// Elementpfad zu Verweisen: Namen der umgebenden `item`/`control` bzw. die ID eines
/// Verzeichniseintrags.
fn element_label(stack: &[&Element]) -> String {
    let mut parts = Vec::new();
    for e in stack {
        if e.name != "item" && e.name != "control" {
            continue;
        }
        let name = e.get_attr("name").map(str::to_owned).or_else(|| {
            e.children_named("property")
                .chain(
                    e.children_named("properties")
                        .flat_map(|p| p.children_named("property")),
                )
                .find(|p| p.get_attr("name") == Some("ID"))
                .and_then(|p| p.get_attr("value"))
                .map(|v| format!("ID {v}"))
        });
        let class = e.get_attr("class").or_else(|| e.get_attr("link"));
        match (name, class) {
            (Some(n), Some(c)) => parts.push(format!("{n} ({c})")),
            (Some(n), None) => parts.push(n),
            (None, Some(c)) => parts.push(format!("({c})")),
            (None, None) => {}
        }
    }
    parts.join("/")
}

fn find_refs<'a>(e: &'a Element, id: &str, stack: &mut Vec<&'a Element>, out: &mut Vec<String>) {
    if e.get_attr("link") == Some(id) && e.name == "property" {
        let prop = e.get_attr("name").unwrap_or("?");
        let attrs: Vec<(String, String)> = e
            .attributes
            .iter()
            .filter(|(k, _)| k != "name")
            .cloned()
            .collect();
        out.push(format!(
            "{} | {prop} | {}",
            element_label(stack),
            attrs_text(&attrs)
        ));
    }
    stack.push(e);
    for c in &e.children {
        find_refs(c, id, stack, out);
    }
    stack.pop();
}

/// Bild `name` mit Bildsatz: (dpi, Ressourcenname, Bild) je Variante, Grundbild (96 dpi)
/// zuerst; dazu die Zeile zum Bildsatz.
fn image_variants(skin: &Skin, name: &str) -> (String, Vec<(u32, String, Option<SkinImage>)>) {
    // umgewandelte ACS3/ACS4-Skins haben `ifam` aus der Umwandlung (Antwort 569)
    let load = |n: &str| {
        skin.resolve(Some(ResourceKind::Image), n)
            .and_then(|r| read_image(&r.data).ok())
    };
    if let Some(set) = skin.resolve(Some(ResourceKind::ImageSet), name) {
        let parsed = read_any(&set.data)
            .ok()
            .and_then(|(_, d)| d.into_single_root().ok())
            .and_then(|e| ImageSet::from_element(&e).ok());
        if let Some(s) = parsed {
            let base = s.select(96).map(|v| (v.dpi, v.image.clone()));
            let mut list = Vec::new();
            if let Some((dpi, img)) = &base {
                list.push((*dpi, img.clone(), load(img)));
            }
            for v in &s.variants {
                if base.as_ref().is_some_and(|b| b.0 == v.dpi) {
                    continue;
                }
                list.push((v.dpi, v.image.clone(), load(&v.image)));
            }
            let all: Vec<String> = s
                .variants
                .iter()
                .map(|v| format!("{} dpi {}", v.dpi, v.image))
                .collect();
            return (format!("Bildsatz {} | {}", set.name, all.join(", ")), list);
        }
        return (format!("Bildsatz {} nicht lesbar", set.name), Vec::new());
    }
    let img = skin.resolve(Some(ResourceKind::Image), name);
    let line = match img {
        Some(r) => format!("kein Bildsatz | Bild {}", r.name),
        None => format!("kein Bildsatz | Bild „{name}“ nicht gefunden"),
    };
    let name = img.map_or(name.to_owned(), |r| r.name.clone());
    let data = load(&name);
    (line, vec![(96, name, data)])
}

/// Wert aus `ifam`: Code (≤ 4) oder ARGB-Farbe (§4.5 [UNBESTÄTIGT]).
fn ifam_value(v: u32) -> String {
    if jam_skin_format::image::FrameColors::is_code(v) {
        format!("Code {v}")
    } else {
        format!("#{v:08X}")
    }
}

fn write_image(
    out: &mut String,
    dpi: u32,
    name: &str,
    img: Option<&SkinImage>,
    dst: Option<(i32, i32)>,
) {
    let Some(img) = img else {
        let _ = writeln!(out, "Bild {name} ({dpi} dpi) | nicht lesbar");
        return;
    };
    let n = img.frame_count();
    let orient = match img.orientation() {
        Orientation::Horizontal => "nebeneinander".to_owned(),
        Orientation::Vertical => "untereinander".to_owned(),
        Orientation::Other(b) => format!("anders ({b})"),
    };
    let m = img.margins();
    let d = img.layout.map(|l| l.content_offsets).unwrap_or_default();
    let mut line = format!(
        "Bild {name} ({dpi} dpi) | {:?} | {}x{} | {n} Einzelbilder {orient} | Streckmodus {} | A {},{},{},{} | D {},{},{},{}",
        img.source,
        img.width(),
        img.height(),
        stretch_name(img.draw.map(|d| d.stretch)),
        m.left,
        m.top,
        m.right,
        m.bottom,
        d.left,
        d.top,
        d.right,
        d.bottom
    );
    if img.uses_tile_areas() {
        let l = img.layout.unwrap_or_default();
        let _ = write!(
            line,
            " | Tile Areas {:?} {},{} {},{}",
            l.tile_direction,
            l.tile_areas[0].position,
            l.tile_areas[0].length,
            l.tile_areas[1].position,
            l.tile_areas[1].length
        );
    } else {
        line.push_str(" | Tile Areas aus");
    }
    match img.draw {
        Some(dr) => {
            let _ = write!(line, " | Flags 0x{:08X}", dr.flags.0);
        }
        None => line.push_str(" | Flags - (kein draw)"),
    }
    if let Some(x) = img.xdpi {
        let _ = write!(line, " | XDPI {x}");
    }
    // `fram`/`ifam` (`skin-image-formats.md` §4.4/§4.5): Kopf A, B; je Einzelbild unten
    match &img.fram {
        Some(f) => {
            let _ = write!(
                line,
                " | fram A {} B {} ({} Werte)",
                f.a,
                f.b,
                f.values.len()
            );
        }
        None => line.push_str(" | fram -"),
    }
    match &img.ifam {
        Some(f) => {
            let _ = write!(
                line,
                " | ifam A {} B {} ({} Paare)",
                f.a,
                f.b,
                f.entries.len()
            );
        }
        None => line.push_str(" | ifam -"),
    }
    out.push_str(&line);
    out.push('\n');
    for k in 0..n.max(1) {
        let Some(fr) = img.frame_rect(k) else {
            continue;
        };
        let target = dst.unwrap_or((fr.width as i32 * 2, fr.height as i32 * 2));
        let mut line = format!(
            "  Einzelbild {k} | {},{},{},{}",
            fr.x, fr.y, fr.width, fr.height
        );
        // BUG-141 (Antwort 572): Deckkraft der Mitte eines 9-Slice (innerhalb der Ränder A)
        if !m.is_zero() {
            let (l, t) = (m.left.min(fr.width), m.top.min(fr.height));
            let w = fr.width.saturating_sub(m.left + m.right);
            let h = fr.height.saturating_sub(m.top + m.bottom);
            let alpha = img.pixels.as_ref().and_then(|px| {
                let mut lo = u8::MAX;
                let mut hi = 0u8;
                for y in fr.y + t..fr.y + t + h {
                    for x in fr.x + l..fr.x + l + w {
                        let a = px.pixel(x, y)?[3];
                        lo = lo.min(a);
                        hi = hi.max(a);
                    }
                }
                (w > 0 && h > 0).then_some((lo, hi))
            });
            match alpha {
                Some((lo, hi)) => {
                    let _ = write!(line, " | Mitte {w}x{h} Alpha {lo}..{hi}");
                }
                None => line.push_str(" | Mitte leer"),
            }
        }
        match draw_rule(img, k, target) {
            Some(r) => {
                let yn = |b: bool| if b { "ja" } else { "nein" };
                let _ = write!(
                    line,
                    " | einfarbig {} | Zeilen gleich {} | Spalten gleich {} | Regel „gleiche Zeilen füllen“ {} | Ziel {}x{}: {}{}",
                    yn(r.uniform),
                    yn(r.rows_equal),
                    yn(r.cols_equal),
                    if r.equal_rule { "gilt" } else { "gilt nicht" },
                    target.0,
                    target.1,
                    match r.fill {
                        Some(FillAxis::Height) => "füllt Höhe, ",
                        Some(FillAxis::Width) => "füllt Breite, ",
                        None => "",
                    },
                    method_name(r.method)
                );
            }
            None => line.push_str(" | keine Pixel"),
        }
        if let Some(f) = &img.fram {
            match f.values.get(k as usize) {
                Some(v) => {
                    let _ = write!(line, " | fram {v}");
                }
                None => line.push_str(" | fram fehlt"),
            }
        }
        if let Some(f) = &img.ifam {
            match f.entries.get(k as usize) {
                Some(&(x, y)) => {
                    let _ = write!(line, " | ifam X {} Y {}", ifam_value(x), ifam_value(y));
                }
                None => line.push_str(" | ifam fehlt"),
            }
        }
        out.push_str(&line);
        out.push('\n');
    }
}

/// `jam-theme res`: Kette der Verzeichnis-ID `id` bis zum Bild, Verweise, Bilddaten und
/// Zeichenregel (Zielgröße `dst`, Vorgabe: doppelte Größe des Einzelbilds).
pub fn res_report(skin: &Skin, id: &str, dst: Option<(i32, i32)>) -> Result<String, String> {
    let mut warnings = Vec::new();
    let resources = load_schema(skin)
        .map(|s| Resources::from_schema(&s, &mut warnings))
        .unwrap_or_default();
    let mut out = String::new();
    let _ = writeln!(out, "# Ressource {id}");
    // Verweise in allen Layout-Dokumenten (Schema eingeschlossen)
    for r in skin
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Layout)
    {
        let Ok((_, doc)) = read_any(&r.data) else {
            continue;
        };
        let mut found = Vec::new();
        for root in &doc.roots {
            find_refs(root, id, &mut Vec::new(), &mut found);
        }
        for f in found {
            let _ = writeln!(out, "Verweis | {} | {f}", r.name);
        }
    }
    let image = match resources.get(id) {
        None => {
            let _ = writeln!(out, "Kette | keine Verzeichnis-ID, als Bildname gelesen");
            Some(id.to_owned())
        }
        Some(e) if e.class() != ResourceClass::Texture => {
            // Unterwerte (`<property name="Value" value="…"/>`, `ID`) wie Attribute
            let mut attrs = e.resource.attributes.clone();
            for c in &e.resource.children {
                if let (Some(k), Some(v)) = (c.get_attr("name"), c.get_attr("value")) {
                    attrs.push((k.to_owned(), v.to_owned()));
                }
            }
            let _ = writeln!(
                out,
                "Kette | {id} ({}) | {}",
                e.class_name,
                attrs_text(&attrs)
            );
            if e.class() == ResourceClass::Color {
                if let Some(c) = resources.color(id) {
                    let _ = writeln!(out, "Farbe | #{c:08X}");
                }
            }
            None
        }
        Some(_) => {
            let start = TextureRef {
                value: None,
                link: Some(id.to_owned()),
                attrs: Vec::new(),
            };
            for step in resources.texture_chain(&start) {
                if let Some(e) = resources.get(&step) {
                    let _ = writeln!(
                        out,
                        "Kette | {step} ({}) | {}",
                        e.class_name,
                        attrs_text(&e.resource.attributes)
                    );
                }
            }
            match resources.resolve_texture(&start) {
                Some(t) => {
                    let _ = writeln!(
                        out,
                        "Aufgelöst | Bild {} | {}",
                        t.image,
                        attrs_text(&t.attrs)
                    );
                    let at: Vec<String> = REF_ATTRS
                        .iter()
                        .map(|a| format!("{a}={}", t.attr(a).unwrap_or("-")))
                        .collect();
                    let _ = writeln!(out, "Attribute der Kette | {}", at.join(" "));
                    Some(t.image)
                }
                None => {
                    let _ = writeln!(out, "Aufgelöst | kein Bild");
                    None
                }
            }
        }
    };
    if let Some(name) = image {
        let (set_line, variants) = image_variants(skin, &name);
        let _ = writeln!(out, "{set_line}");
        for (dpi, n, img) in &variants {
            write_image(&mut out, *dpi, n, img.as_ref(), dst);
        }
    }
    Ok(out)
}
