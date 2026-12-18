//! Wiedergabezustand (`skin-data-providers.md` v0.17 §11) und Titelmakros (`skin-templates.md`
//! v0.3 §3), Testversion T2. Synthetische WAV-Datei wie im Spec-Beispiel (44,1 kHz, 16 Bit,
//! Stereo, 95 s, 16 758 158 Bytes, RIFF-INFO-Tags hinter den Audiodaten), zur Laufzeit erzeugt.
//! Der Ablauf entspricht `skin-render --state`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jam_skin_engine::{Form, PlayStatus, PlaybackState, StateFile, TrackData};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut v = id.to_vec();
    v.extend_from_slice(&(data.len() as u32).to_le_bytes());
    v.extend_from_slice(data);
    if data.len() % 2 == 1 {
        v.push(0);
    }
    v
}

/// PCM-WAV (16 Bit) mit Stille; INFO-Liste hinter `data`.
fn wav(path: &Path, rate: u32, channels: u16, secs: u32, info: &[(&[u8; 4], &str)]) {
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&rate.to_le_bytes());
    fmt.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    fmt.extend_from_slice(&(channels * 2).to_le_bytes());
    fmt.extend_from_slice(&16u16.to_le_bytes());
    let data = vec![0u8; (rate * u32::from(channels) * 2 * secs) as usize];
    let mut list = b"INFO".to_vec();
    for (id, s) in info {
        let mut z = s.as_bytes().to_vec();
        z.push(0);
        list.extend(chunk(id, &z));
    }
    let body = [
        chunk(b"fmt ", &fmt),
        chunk(b"data", &data),
        chunk(b"LIST", &list),
    ]
    .concat();
    let mut f = b"RIFF".to_vec();
    f.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    f.extend_from_slice(b"WAVE");
    f.extend_from_slice(&body);
    std::fs::write(path, f).unwrap();
}

/// Ordner mit `01 Morning Light.wav` (Spec-Beispiel).
fn audio_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jam-t2-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    wav(
        &dir.join("01 Morning Light.wav"),
        44_100,
        2,
        95,
        &[
            (b"INAM", "Morning Light"),
            (b"IART", "Jam Test Band"),
            (b"IPRD", "First Album"),
            (b"ITRK", "1"),
            (b"ICRD", "2026"),
            (b"IGNR", "Test"),
        ],
    );
    dir
}

/// Wie `skin-render --state`: Zustandsdatei lesen, laufenden Titel aus der Datei lesen.
fn load_state(path: &Path) -> PlaybackState {
    let mut st = StateFile::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    st.resolve(path.parent().unwrap());
    let track = st.current_file().map(|f| {
        let (_, info) = jam_audio::FileDecoder::open(f, jam_core::TrackId(0)).unwrap();
        let size = std::fs::metadata(f).unwrap().len();
        TrackData::from_core(&info, size, st.index)
    });
    st.playback(track)
}

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn link(source: &str, pin: &str, target: &str, expr: &str) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target);
    if !expr.is_empty() {
        l = l.attr("Expression", expr);
    }
    l
}

fn control(name: &str, template: &str, source: &str, pin: &str) -> Element {
    Element::new("control")
        .attr("class", "TextDisplay")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", "0,0,0,0")
                        .attr("Size", "100,10"),
                )
                .child(prop("Template", template))
                .child(
                    Element::new("property")
                        .attr("name", "Bindings")
                        .child(link(source, pin, "DisplayValue", "")),
                ),
        )
}

/// Testformular nach dem Muster von `JAMTEST-TM`: Textanzeigen `X=[%X]` an `FileInfo`,
/// `X=[%v]` an den Zeit-Pins, ein Container, der nur bei „pausiert“ sichtbar ist.
fn form() -> Form {
    let fi = |m: &str| control(m, &format!("{m}=[%{m}]"), "prvPlayingFileInfo", "FileInfo");
    let mut controls: Vec<Element> = [
        "A",
        "R",
        "T",
        "Y",
        "G",
        "B",
        "H",
        "C",
        "S",
        "L",
        "E",
        "F",
        "BitDepth",
        "TrackNumber",
        "Index",
        "Rating",
        "M",
        "I",
    ]
    .iter()
    .map(|m| fi(m))
    .collect();
    controls.push(control("V", "V=[%v]", "prvPlayingFileInfo", "FileInfo"));
    for pin in [
        "TrackPosition",
        "TrackDuration",
        "TrackPositionRemaining",
        "Progress",
    ] {
        controls.push(control(pin, &format!("{pin}=[%v]"), "prvPlayerState", pin));
    }
    for pin in ["BitRate", "SampleRate", "Mark"] {
        controls.push(control(
            pin,
            &format!("{pin}=[%v]"),
            "prvPlayingFileInfo",
            pin,
        ));
    }
    controls.push(control(
        "Playlist",
        "PL=[%v]",
        "prvPlaylistManager",
        "ActivePlaylistName",
    ));
    controls.push(control("Volume", "Vol=[%v]", "prvVolume", "Progress"));
    let mut cs = Element::new("controls");
    cs.children = controls;
    let paused = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Paused")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laTop"))
                .child(prop("SizeMinimal", "10,10"))
                .child(
                    Element::new("property")
                        .attr("name", "Bindings")
                        .child(link("prvPlayerState", "State", "Visibility", "Value = 2")),
                ),
        );
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))
        .child(cs);
    let doc = Element::new("layout").child(Element::new("items").child(paused).child(root));
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    Form::load(&s, "Main").unwrap()
}

fn text(f: &Form, name: &str) -> Option<String> {
    let i = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap();
    f.text_of(i)
}

fn visible(f: &Form, name: &str) -> bool {
    f.find(name).unwrap().visible
}

/// §11 „pausiert bei 0:05“ und §3 (Werte im Beispiel); Metadaten aus RIFF-INFO hinter `data`.
#[test]
fn paused_state_from_wav() {
    let dir = audio_dir("paused");
    let wav = dir.join("01 Morning Light.wav");
    assert_eq!(std::fs::metadata(&wav).unwrap().len(), 16_758_158);
    let state = dir.join("state.txt");
    std::fs::write(
        &state,
        "file = 01 Morning Light.wav\nindex = 1\nstate = pause\nposition = 5.53\nvolume = 0.8\n",
    )
    .unwrap();
    let st = load_state(&state);
    assert_eq!(st.status, PlayStatus::Paused);
    let t = st.track.as_ref().unwrap();
    assert_eq!(t.title.as_deref(), Some("Morning Light"));
    assert_eq!(t.artist.as_deref(), Some("Jam Test Band"));
    assert_eq!(t.track_number, Some(1));
    assert_eq!(t.duration_ms, 95_000);

    let mut f = form();
    // Ruhezustand: FileInfo-Elemente ganz leer, Zeiten 00:00:00, Container verborgen
    assert_eq!(text(&f, "T"), None);
    assert_eq!(
        text(&f, "TrackPosition").as_deref(),
        Some("TrackPosition=[00:00:00]")
    );
    assert_eq!(text(&f, "SampleRate").as_deref(), Some("SampleRate=[000]"));
    assert!(!visible(&f, "Paused"));

    f.set_pin_source(Arc::new(st.pin_source()));
    for (name, want) in [
        ("A", "A=[First Album]"),
        ("R", "R=[Jam Test Band]"),
        ("T", "T=[Morning Light]"),
        ("Y", "Y=[2026]"),
        ("G", "G=[Test]"),
        ("B", "B=[1411 kbps]"),
        ("H", "H=[44 kHz]"),
        ("C", "C=[Stereo]"),
        ("S", "S=[15.98 MB]"),
        ("L", "L=[1:35]"),
        ("E", "E=[WAV]"),
        ("F", "F=[01 Morning Light]"),
        ("BitDepth", "BitDepth=[16 bit]"),
        ("TrackNumber", "TrackNumber=[1]"),
        ("Index", "Index=[01]"),
        ("Rating", "Rating=[-]"),
        ("M", "M=[]"),
        ("I", "I=["),
        ("V", "V=["),
        ("TrackPosition", "TrackPosition=[00:00:05]"),
        ("TrackDuration", "TrackDuration=[00:01:35]"),
        (
            "TrackPositionRemaining",
            "TrackPositionRemaining=[-00:01:30]",
        ),
        ("Progress", "Progress=[5.82%]"),
        ("BitRate", "BitRate=[1411]"),
        ("SampleRate", "SampleRate=[044]"),
        ("Mark", "Mark=[0]"),
        ("Playlist", "PL=[Default]"),
        ("Volume", "Vol=[80.00%]"),
    ] {
        assert_eq!(text(&f, name).as_deref(), Some(want), "{name}");
    }
    // Sichtbarkeit neu berechnet (State 2)
    assert!(visible(&f, "Paused"));

    // §11 „gestoppt“ mit geladener Playlist: wie Ruhezustand
    std::fs::write(&state, "file = 01 Morning Light.wav\nstate = stop\n").unwrap();
    let st = load_state(&state);
    f.set_pin_source(Arc::new(st.pin_source()));
    assert_eq!(text(&f, "T"), None);
    assert_eq!(
        text(&f, "TrackDuration").as_deref(),
        Some("TrackDuration=[00:00:00]")
    );
    assert_eq!(text(&f, "Progress").as_deref(), Some("Progress=[0.00%]"));
    assert_eq!(text(&f, "BitRate").as_deref(), Some("BitRate=[0]"));
    assert!(!visible(&f, "Paused"));
    let _ = std::fs::remove_dir_all(&dir);
}
