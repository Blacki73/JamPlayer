//! Testversion T6: Skripte im Betrieb (`docs/spec/skin-script-runtime.md` v0.5 §2.2, §5):
//! Mausereignisse und ihre Reihenfolge, `OnResize`, Timer und Verzögerer mit simulierter Zeit,
//! Animator-Bildfolge, Laufzeitfehler einmal je Skript und Ort. Alle Skins und Skripte
//! synthetisch.

#[path = "common/pascal.rs"]
mod pascal;

use jam_render::Surface;
use jam_skin_engine::{Form, MouseButton};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn nested(name: &str, children: Vec<Element>) -> Element {
    let mut p = Element::new("property").attr("name", name);
    p.children = children;
    p
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

fn provider(name: &str, class: &str, list: &[(&str, &str)], inputs: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    if !inputs.is_empty() {
        p.children.push(nested("Bindings", inputs));
    }
    Element::new("provider")
        .attr("name", name)
        .attr("class", class)
        .child(p)
}

fn placed(
    class: &str,
    name: &str,
    anchors: &str,
    margins: (i32, i32, i32, i32),
    size: (i32, i32),
    props: Vec<Element>,
) -> Element {
    let (l, t, r, b) = margins;
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", anchors)
            .attr("margins", format!("{l},{t},{r},{b}"))
            .attr("Size", format!("{},{}", size.0, size.1)),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn control(class: &str, name: &str, r: (i32, i32, i32, i32), props: Vec<Element>) -> Element {
    placed(class, name, "1,1,0,0", (r.0, r.1, 0, 0), (r.2, r.3), props)
}

/// Unsichtbare Textanzeige als Protokoll (`Template` sammelt die Aufrufe).
fn log_label() -> Element {
    control("TextDisplay", "Lbl", (0, 90, 10, 10), vec![])
}

fn script(name: &str, src: &str) -> Resource {
    Resource {
        kind: ResourceKind::Script,
        name: name.into(),
        data: pascal::fsxml(src),
    }
}

/// Handler-Skript: hängt `tag:Sender[(X,Y[,Button])];` an das Protokoll.
fn tag_script(tag: &str, xy: bool, button: bool) -> String {
    let mut extra = String::new();
    if xy {
        extra.push_str(
            "t := t + '(' + VarToStr(Arguments.Get('X')) + ',' + VarToStr(Arguments.Get('Y'));",
        );
        if button {
            extra.push_str("t := t + ',' + VarToStr(Arguments.Get('Button'));");
        }
        extra.push_str("t := t + ')';");
    }
    format!(
        "procedure Execute(Sender, Arguments: TComponent);
         var t: string;
         begin
           t := FindObject('Lbl').Get('Template') + '{tag}:';
           if Sender = nil then t := t + 'nil' else t := t + Sender.Get('Name');
           {extra}
           FindObject('Lbl').Set('Template', t + ';');
         end;"
    )
}

/// Handler `H<tag>` mit Skript `s<tag>`.
fn handler(tag: &str, xy: bool, button: bool) -> (Element, Resource) {
    (
        provider(
            &format!("H{tag}"),
            "ScriptableEventHandler",
            &[("Script", &format!("s{tag}"))],
            vec![],
        ),
        script(&format!("s{tag}"), &tag_script(tag, xy, button)),
    )
}

fn skin(providers: Vec<Element>, controls: Vec<Element>, mut resources: Vec<Resource>) -> Skin {
    let mut p = Element::new("providers");
    p.children = providers;
    let schema = Element::new("skin")
        .child(p)
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut c = Element::new("controls");
    c.children = controls;
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))
        .child(c);
    let mut items = Element::new("items");
    items.children = vec![root];
    let main = Element::new("layout").child(items);
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&schema).unwrap(),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&main).unwrap(),
    });
    s.resources.append(&mut resources);
    s
}

fn load(s: &Skin, size: (u32, u32)) -> Form {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout(size);
    f
}

fn log(f: &Form) -> String {
    f.find("Lbl")
        .unwrap()
        .properties
        .iter()
        .find(|p| p.get_attr("name") == Some("Template"))
        .and_then(|p| p.get_attr("value"))
        .unwrap_or_default()
        .to_owned()
}

/// Löscht das Protokoll (über ein Skript, damit Bindings neu laufen).
fn clear(f: &mut Form) -> String {
    let s = log(f);
    f.run_event_handler(
        "HClear",
        jam_skin_engine::script::Value::Nil,
        jam_skin_engine::script::Value::Nil,
    )
    .unwrap();
    s
}

fn clear_handler() -> (Element, Resource) {
    (
        provider(
            "HClear",
            "ScriptableEventHandler",
            &[("Script", "sClear")],
            vec![],
        ),
        script(
            "sClear",
            "procedure Execute(Sender, Arguments: TComponent);
             begin FindObject('Lbl').Set('Template', ''); end;",
        ),
    )
}

// ---------------------------------------------------------------- Mausereignisse

/// Reihenfolge: Enter, Move (X/Y relativ), Down (mit Button), Move am eingefangenen Element
/// auch außerhalb, beim Loslassen Click vor Up, danach Leave/Enter beim Wechsel; rechte Taste
/// `mbRight`; kein Click beim Loslassen außerhalb.
#[test]
fn mouse_event_order() {
    let mut providers = Vec::new();
    let mut res = Vec::new();
    for (tag, xy, b) in [
        ("E", false, false),
        ("L", false, false),
        ("D", true, true),
        ("M", true, false),
        ("U", true, true),
        ("C", false, false),
    ] {
        let (p, r) = handler(tag, xy, b);
        providers.push(p);
        res.push(r);
    }
    let (p, r) = clear_handler();
    providers.push(p);
    res.push(r);
    let events = |extra: bool| {
        let mut v = vec![prop("OnMouseEnter", "HE"), prop("OnMouseLeave", "HL")];
        if extra {
            v.extend([
                prop("OnMouseDown", "HD"),
                prop("OnMouseMove", "HM"),
                prop("OnMouseUp", "HU"),
                prop("OnClick", "HC"),
            ]);
        }
        v
    };
    let s = skin(
        providers,
        vec![
            control("Button", "B", (10, 10, 40, 20), events(true)),
            control("Button", "K", (100, 10, 40, 20), events(false)),
            log_label(),
        ],
        res,
    );
    let mut f = load(&s, (200, 100));
    assert_eq!(log(&f), "");
    f.pointer_move(15, 15);
    assert_eq!(clear(&mut f), "E:B;M:B(5,5);");
    f.pointer_down(20, 16, MouseButton::Left);
    assert_eq!(clear(&mut f), "D:B(10,6,mbLeft);");
    // eingefangen: Move an B, kein Leave/Enter
    f.pointer_move(120, 15);
    assert_eq!(clear(&mut f), "M:B(110,5);");
    f.pointer_move(25, 15);
    f.pointer_up(25, 15, MouseButton::Left);
    assert_eq!(clear(&mut f), "M:B(15,5);C:B;U:B(15,5,mbLeft);");
    // Wechsel zu K
    f.pointer_move(120, 15);
    assert_eq!(clear(&mut f), "L:B;E:K;");
    // Fenster verlassen
    f.pointer_leave();
    assert_eq!(clear(&mut f), "L:K;");
    // rechte Taste
    f.pointer_move(15, 15);
    clear(&mut f);
    f.pointer_down(15, 15, MouseButton::Right);
    f.pointer_up(15, 15, MouseButton::Right);
    assert_eq!(clear(&mut f), "D:B(5,5,mbRight);U:B(5,5,mbRight);");
    // außerhalb losgelassen: kein Click
    f.pointer_down(15, 15, MouseButton::Left);
    f.pointer_move(150, 50);
    f.pointer_up(150, 50, MouseButton::Left);
    assert_eq!(
        clear(&mut f),
        "D:B(5,5,mbLeft);M:B(140,40);U:B(140,40,mbLeft);"
    );
    // Execute aus einem Skript: Sender nil
    f.run_event_handler(
        "HC",
        jam_skin_engine::script::Value::Nil,
        jam_skin_engine::script::Value::Nil,
    )
    .unwrap();
    assert_eq!(clear(&mut f), "C:nil;");
}

/// `OnResize`: nicht beim ersten Layout, danach bei jeder Größenänderung des Elements.
#[test]
fn on_resize() {
    let (p, r) = handler("R", false, false);
    let s = skin(
        vec![p],
        vec![
            placed(
                "Panel",
                "W",
                "1,1,1,0",
                (0, 0, 10, 0),
                (50, 20),
                vec![prop("OnResize", "HR")],
            ),
            log_label(),
        ],
        vec![r],
    );
    let mut f = load(&s, (200, 100));
    assert_eq!(log(&f), "");
    let w0 = f.find("W").unwrap().rect.w;
    f.layout((300, 100));
    assert_ne!(f.find("W").unwrap().rect.w, w0);
    assert_eq!(log(&f), "R:W;");
    // gleiche Größe: kein Aufruf
    f.layout((300, 100));
    assert_eq!(log(&f), "R:W;");
    f.layout((250, 100));
    assert_eq!(log(&f), "R:W;R:W;");
}

// ------------------------------------------------------------ Timer, Verzögerer

/// Timer mit `Interval` 100: erster Aufruf nach 100 ms, dann alle 100 ms; `Enabled` aus dem
/// Skript abschalten und wieder an (dann wieder erst nach einem Intervall); `Accessibility` 0
/// hält ihn an; ohne Takt nichts.
#[test]
fn timer_ticks() {
    let (h, hs) = handler("T", false, false);
    let (c, cs) = clear_handler();
    let toggle = |on: &str| {
        format!(
            "procedure Execute(Sender, Arguments: TComponent);
             begin FindObject('T').Set('Enabled', {on}); end;"
        )
    };
    let s = skin(
        vec![
            h,
            c,
            provider(
                "T",
                "LogicalOperatorTimer",
                &[("Interval", "100")],
                vec![link("HT", "Action", "Action")],
            ),
            provider(
                "Off",
                "ScriptableEventHandler",
                &[("Script", "sOff")],
                vec![],
            ),
            provider("On", "ScriptableEventHandler", &[("Script", "sOn")], vec![]),
            provider("K0", "ScriptableEventHandler", &[("Script", "sK0")], vec![]),
            provider(
                "K",
                "LogicalOperatorCounter",
                &[("Module", "2"), ("PositionDefault", "1")],
                vec![],
            ),
            provider(
                "T2",
                "LogicalOperatorTimer",
                &[("Interval", "50")],
                vec![
                    link("HT", "Action", "Action"),
                    link("K", "Position", "Accessibility"),
                ],
            ),
        ],
        vec![log_label()],
        vec![
            hs,
            cs,
            script("sOff", &toggle("False")),
            script("sOn", &toggle("True")),
            script(
                "sK0",
                "procedure Execute(Sender, Arguments: TComponent);
                 begin FindObject('K').Set('Position', 0); end;",
            ),
        ],
    );
    let mut f = load(&s, (200, 100));
    assert!(f.has_clock_work());
    // T2 läuft (K = 1): alle 50 ms; T alle 100 ms
    f.advance_clock(0);
    assert_eq!(f.next_wakeup(), Some(50));
    f.advance_clock(99);
    assert_eq!(clear(&mut f), "T:T2;");
    // gleiche Fälligkeit: Reihenfolge der Provider
    f.advance_clock(100);
    assert_eq!(clear(&mut f), "T:T;T:T2;");
    f.advance_clock(305);
    assert_eq!(clear(&mut f), "T:T2;T:T;T:T2;T:T2;T:T;T:T2;");
    // T2 anhalten (K → 0), T abschalten
    let nil = jam_skin_engine::script::Value::Nil;
    f.run_event_handler("Off", nil.clone(), nil.clone())
        .unwrap();
    f.run_event_handler("K0", nil.clone(), nil.clone()).unwrap();
    f.advance_clock(1000);
    assert_eq!(clear(&mut f), "");
    assert_eq!(f.next_wakeup(), None);
    // wieder an: erster Aufruf ein Intervall später
    f.run_event_handler("On", nil.clone(), nil).unwrap();
    f.advance_clock(1050);
    assert_eq!(clear(&mut f), "");
    f.advance_clock(1100);
    assert_eq!(clear(&mut f), "T:T;");
}

/// Verzögerer, `Interval` 200: `Result` folgt `Value1` erst 200 ms nach der letzten Änderung;
/// ändert sich der Wert vorher zurück, wird nichts gemeldet.
#[test]
fn delayer() {
    let set = |v: i32| {
        format!(
            "procedure Execute(Sender, Arguments: TComponent);
             begin FindObject('K').Set('Position', {v}); end;"
        )
    };
    let s = skin(
        vec![
            provider(
                "K",
                "LogicalOperatorCounter",
                &[("Module", "2"), ("PositionDefault", "1")],
                vec![],
            ),
            provider(
                "D",
                "LogicalOperatorDelayer",
                &[("Interval", "200")],
                vec![link("K", "Position", "Value1")],
            ),
            provider("S0", "ScriptableEventHandler", &[("Script", "s0")], vec![]),
            provider("S1", "ScriptableEventHandler", &[("Script", "s1")], vec![]),
        ],
        vec![control(
            "Panel",
            "V",
            (0, 0, 10, 10),
            vec![nested("Bindings", vec![link("D", "Result", "Visibility")])],
        )],
        vec![script("s0", &set(0)), script("s1", &set(1))],
    );
    let nil = jam_skin_engine::script::Value::Nil;
    let mut f = load(&s, (100, 100));
    assert!(f.find("V").unwrap().visible);
    f.advance_clock(0);
    f.run_event_handler("S0", nil.clone(), nil.clone()).unwrap();
    // sofort: noch der alte Wert
    assert!(f.find("V").unwrap().visible);
    f.advance_clock(10);
    assert_eq!(f.next_wakeup(), Some(210));
    f.advance_clock(200);
    assert!(f.find("V").unwrap().visible);
    f.advance_clock(210);
    assert!(!f.find("V").unwrap().visible);
    // hin und zurück vor Ablauf: keine Meldung
    f.run_event_handler("S1", nil.clone(), nil.clone()).unwrap();
    f.advance_clock(300);
    f.run_event_handler("S0", nil.clone(), nil).unwrap();
    f.advance_clock(350);
    f.advance_clock(1000);
    assert!(!f.find("V").unwrap().visible);
    assert_eq!(f.next_wakeup(), None);
}

// ------------------------------------------------------------------ Animator

const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}
const COLORS: [[u8; 4]; 4] = [px(255, 0, 0), px(0, 255, 0), px(0, 0, 255), px(255, 255, 0)];

fn image(name: &str, colors: &[[u8; 4]]) -> Resource {
    let (fw, fh) = (10u32, 10u32);
    let n = colors.len() as u32;
    let mut data = Vec::new();
    for _ in 0..fh {
        for x in 0..fw * n {
            data.extend_from_slice(&colors[(x / fw) as usize]);
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: fw * n,
            height: fh,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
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
    Resource {
        kind: ResourceKind::Image,
        name: name.into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

fn pixel(f: &Form, x: i32, y: i32) -> [u8; 4] {
    let mut s = Surface::new(100, 100).unwrap();
    f.render(&mut s);
    s.pixel(x, y).unwrap()
}

/// Animator: Bild ⌊t / Intervall⌋ mod 4, zwei Animatoren mit gleichem Intervall im
/// Gleichtakt, `AnimationReserved` ohne Wirkung, ohne Intervall Bild 0, `Accessibility` 0 hält
/// Bild 0; `AnimationFrameIndex` als Quelle.
#[test]
fn animator_frames() {
    let anim = |name: &str, x: i32, extra: Vec<Element>| {
        let mut p = vec![prop("Skin", "anim")];
        p.extend(extra);
        control("Animator", name, (x, 0, 10, 10), p)
    };
    let s = skin(
        vec![provider(
            "K",
            "LogicalOperatorCounter",
            &[("Module", "2"), ("PositionDefault", "0")],
            vec![],
        )],
        vec![
            anim("A", 0, vec![prop("AnimationInterval", "500")]),
            anim(
                "A2",
                20,
                vec![
                    prop("AnimationInterval", "500"),
                    prop("AnimationReserved", "1"),
                ],
            ),
            anim("A3", 40, vec![]),
            anim(
                "A4",
                60,
                vec![
                    prop("AnimationInterval", "500"),
                    nested("Bindings", vec![link("K", "Position", "Accessibility")]),
                ],
            ),
            control(
                "Panel",
                "V",
                (0, 50, 10, 10),
                vec![nested(
                    "Bindings",
                    vec![link("A", "AnimationFrameIndex", "Visibility")],
                )],
            ),
        ],
        vec![image("anim", &COLORS)],
    );
    let mut f = load(&s, (100, 100));
    assert!(f.has_clock_work());
    assert!(!f.advance_clock(0));
    assert_eq!(pixel(&f, 5, 5), COLORS[0]);
    assert!(!f.find("V").unwrap().visible);
    assert_eq!(f.next_wakeup(), Some(500));
    assert!(!f.advance_clock(499));
    assert!(f.advance_clock(500));
    for x in [5, 25] {
        assert_eq!(pixel(&f, x, 5), COLORS[1]);
    }
    assert_eq!(pixel(&f, 45, 5), COLORS[0]);
    assert_eq!(pixel(&f, 65, 5), COLORS[0]);
    assert!(f.find("V").unwrap().visible);
    f.advance_clock(1500);
    assert_eq!(pixel(&f, 5, 5), COLORS[3]);
    assert_eq!(pixel(&f, 25, 5), COLORS[3]);
    f.advance_clock(2000);
    assert_eq!(pixel(&f, 5, 5), COLORS[0]);
    assert!(!f.find("V").unwrap().visible);
}

// ------------------------------------------------------------- Fehlerverhalten

/// Laufzeitfehler: einmal je Skript und Ort gemeldet, der Skin läuft weiter (nächster Klick
/// ruft das Skript wieder auf).
#[test]
fn runtime_error_reported_once() {
    let (c, cs) = handler("C", false, false);
    let s = skin(
        vec![
            c,
            provider(
                "Bad",
                "ScriptableEventHandler",
                &[("Script", "sBad")],
                vec![],
            ),
        ],
        vec![
            control("Button", "B", (0, 0, 20, 20), vec![prop("OnClick", "Bad")]),
            control("Button", "G", (30, 0, 20, 20), vec![prop("OnClick", "HC")]),
            log_label(),
        ],
        vec![
            cs,
            script(
                "sBad",
                "procedure Execute(Sender, Arguments: TComponent);
                 begin
                   FindObject('Lbl').Set('Template', FindObject('Lbl').Get('Template') + 'x;');
                   // BUG-139: nil-Zugriffe sind kein Fehler mehr; echter Laufzeitfehler
                   FindObject('Lbl').Frobnicate(1);
                 end;",
            ),
        ],
    );
    let mut f = load(&s, (100, 100));
    for _ in 0..3 {
        f.pointer_move(5, 5);
        f.pointer_down(5, 5, MouseButton::Left);
        f.pointer_up(5, 5, MouseButton::Left);
    }
    // dreimal gelaufen, einmal gemeldet
    assert_eq!(log(&f), "x;x;x;");
    let e = f.take_script_errors();
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].contains("Bad") || e[0].contains("sBad"), "{e:?}");
    assert!(f.take_script_errors().is_empty());
    // der Skin läuft weiter
    f.pointer_move(35, 5);
    f.pointer_down(35, 5, MouseButton::Left);
    f.pointer_up(35, 5, MouseButton::Left);
    assert_eq!(log(&f), "x;x;x;C:G;");
}

/// BUG-127 (`skin-kompatibilitaet.md` K4, Charm): `TextDisplayEx` mit BB-Codes – `[url=]` mit
/// leerer Adresse, `Layout` MultiLine, `AutoSize` csHeight, rechtsbündig, Verweisfarbe
/// `FontColorForHyperlinks`, `HitTestByText`, `OnHyperlinkClick`. Der Text bricht in zwei
/// Zeilen um, die Höhe folgt, „old skin“ steht in Verweisfarbe unterstrichen ohne die Codes;
/// ein Klick darauf ruft den Handler, ein Klick auf den übrigen Text nicht.
#[test]
fn hyperlink_in_text_display_ex() {
    if !std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").exists() {
        return;
    }
    let (p, r) = handler("K", false, false);
    let font = nested(
        "Font",
        vec![
            prop("Name", "DejaVu Sans"),
            prop("Height", "-12"),
            prop("Color", "-1"),
        ],
    );
    let info = placed(
        "TextDisplayEx",
        "Info",
        "1,1,0,0",
        (10, 10, 0, 0),
        (120, 14),
        vec![
            prop(
                "Template",
                "Click here to revert to the [url=]old skin[/url].",
            ),
            prop("Layout", "MultiLine"),
            prop("AutoSize", "csHeight"),
            prop("Alignment", "taRightJustify"),
            nested("FontColorForHyperlinks", vec![prop("Value", "4278255360")]),
            prop("HitTestByText", "True"),
            prop("OnHyperlinkClick", "HK"),
            font,
        ],
    );
    let s = skin(vec![p], vec![info, log_label()], vec![r]);
    let mut f = load(&s, (200, 100));
    let k = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Info"))
        .unwrap();
    let pieces = f.text_layouts(k);
    let text: Vec<&str> = pieces.iter().map(|(t, _)| t.as_str()).collect();
    assert!(
        !text.iter().any(|t| t.contains('[')),
        "keine Codes: {text:?}"
    );
    let rows: std::collections::BTreeSet<i32> = pieces.iter().map(|(_, l)| l.baseline).collect();
    assert_eq!(rows.len(), 2, "zwei Zeilen: {text:?}");
    let rect = f.nodes()[k].rect;
    assert!(rect.h > 14, "AutoSize csHeight: {rect:?}");
    // rechtsbündig: jede Zeile endet am rechten Rand
    for &b in &rows {
        let right = pieces
            .iter()
            .filter(|(_, l)| l.baseline == b)
            .map(|(_, l)| l.pen + l.advance)
            .max()
            .unwrap();
        assert!((rect.right() - right).abs() <= 3, "{right} vs {rect:?}");
    }
    // Verweis in Verweisfarbe
    let old = pieces.iter().find(|(t, _)| t == "old").expect("„old“");
    assert_eq!(old.1.color, 0xFF00_FF00, "Verweisfarbe");
    let click_here = pieces.iter().find(|(t, _)| t == "Click").unwrap();
    assert_ne!(click_here.1.color, 0xFF00_FF00);
    // Klick auf den Verweis: Handler; auf den übrigen Text: nichts
    let hit = (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .find(|&(x, y)| f.hyperlink_at(k, x, y).is_some())
        .expect("Verweis trifft");
    assert_eq!(f.hyperlink_at(k, hit.0, hit.1).as_deref(), Some(""));
    let plain = (click_here.1.pen + 2, click_here.1.baseline - 3);
    f.pointer_down(plain.0, plain.1, MouseButton::Left);
    f.pointer_up(plain.0, plain.1, MouseButton::Left);
    assert_eq!(log(&f), "", "Klick auf Text ohne Verweis");
    f.pointer_down(hit.0, hit.1, MouseButton::Left);
    f.pointer_up(hit.0, hit.1, MouseButton::Left);
    assert_eq!(log(&f), "K:Info;", "OnHyperlinkClick");
}

/// Aktions-Schnittstelle für die Tests der Verweise: merkt geöffnete Adressen.
#[derive(Debug, Default)]
struct Urls(std::sync::Mutex<Vec<String>>);

impl jam_skin_engine::ActionHandler for Urls {
    fn execute(&self, _name: &str) -> bool {
        false
    }
    fn open_url(&self, url: &str) -> bool {
        self.0.lock().unwrap().push(url.to_owned());
        true
    }
}

/// Handler-Skript, das `Arguments.Set('Handled', True)` setzt (wie Charm) und protokolliert.
fn handled_script() -> (Element, Resource) {
    (
        provider("HH", "ScriptableEventHandler", &[("Script", "sHH")], vec![]),
        script(
            "sHH",
            "procedure Execute(Sender, Arguments: TComponent);
             begin
               FindObject('Lbl').Set('Template', 'H:' + VarToStr(Arguments.Get('URL')) + ';');
               Arguments.Set('Handled', True);
             end;",
        ),
    )
}

/// Antwort 558 (BUG-127): `Handled` = True im Handler unterdrückt das Öffnen der Adresse,
/// ohne `Handled` öffnet sie nach dem Handler; `HitTestByText` = False – das ganze Rechteck
/// nimmt den Klick an; `[backcolor=…]` wird als Fläche hinter dem Abschnitt gezeichnet.
#[test]
fn hyperlink_handled_hit_area_and_backcolor() {
    if !std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").exists() {
        return;
    }
    let font = || {
        nested(
            "Font",
            vec![
                prop("Name", "DejaVu Sans"),
                prop("Height", "-12"),
                prop("Color", "-1"),
            ],
        )
    };
    let link = |name: &str, handler: &str, by_text: &str| {
        placed(
            "TextDisplayEx",
            name,
            "1,1,0,0",
            (0, 0, 0, 0),
            (160, 20),
            vec![
                prop("Template", "go [url=https://example.invalid/x]there[/url]"),
                prop("HitTestByText", by_text),
                prop("OnHyperlinkClick", handler),
                font(),
            ],
        )
    };
    let (ph, rh) = handled_script();
    let (pk, rk) = handler("K", false, false);
    let back = placed(
        "TextDisplayEx",
        "Back",
        "1,1,0,0",
        (0, 60, 0, 0),
        (160, 20),
        vec![
            prop("Template", "[backcolor=FF0000]redbg[/backcolor]"),
            font(),
        ],
    );
    for (handler_name, by_text, want_urls, want_log) in [
        ("HH", "True", 0, "H:https://example.invalid/x;"),
        ("HK", "True", 1, "K:Info;"),
    ] {
        let s = skin(
            vec![ph.clone(), pk.clone()],
            vec![link("Info", handler_name, by_text), log_label()],
            vec![rh.clone(), rk.clone()],
        );
        let mut f = load(&s, (200, 100));
        let urls = std::sync::Arc::new(Urls::default());
        f.set_action_handler(urls.clone());
        let k = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("Info"))
            .unwrap();
        let r = f.nodes()[k].rect;
        let hit = (r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
            .find(|&(x, y)| f.hyperlink_at(k, x, y).is_some())
            .expect("Verweis");
        f.pointer_down(hit.0, hit.1, MouseButton::Left);
        f.pointer_up(hit.0, hit.1, MouseButton::Left);
        assert_eq!(log(&f), want_log, "{handler_name}");
        assert_eq!(
            urls.0.lock().unwrap().len(),
            want_urls,
            "{handler_name}: Adresse"
        );
    }
    // HitTestByText = False: Klick in eine leere Stelle des Rechtecks trifft den Verweis
    let s = skin(
        vec![pk.clone()],
        vec![link("Info", "HK", "False"), log_label(), back],
        vec![rk.clone()],
    );
    let f = load(&s, (200, 100));
    let k = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Info"))
        .unwrap();
    let r = f.nodes()[k].rect;
    assert!(
        f.hyperlink_at(k, r.right() - 2, r.bottom() - 2).is_some(),
        "ganzes Rechteck"
    );
    // `[backcolor]`: rote Fläche hinter „redbg“
    let mut sf = jam_render::Surface::new(200, 100).unwrap();
    f.render(&mut sf);
    let red = (0..200).any(|x| sf.pixel(x, 70) == Some([0, 0, 255, 255]));
    assert!(red, "Hintergrundfarbe gezeichnet");
}
