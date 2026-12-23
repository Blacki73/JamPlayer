//! Tests Lage/Größe/Ausrichten (Z6).

use super::*;

fn ctl(anchors: &str) -> Element {
    Element::new("control").attr("class", "Button").child(
        Element::new("properties").child(
            Element::new("property")
                .attr("name", "PlaceInfo")
                .attr("anchors", anchors)
                .attr("margins", "10,10,0,0")
                .attr("Size", "20,20"),
        ),
    )
}

fn pi(el: &Element) -> (String, String, String) {
    let p = edit::find_prop(el, &["PlaceInfo".to_owned()]).unwrap();
    let a = |k: &str| p.get_attr(k).unwrap().to_owned();
    (a("anchors"), a("margins"), a("Size"))
}

/// Lage nach `skin-layout.md` §3 aus PlaceInfo bei Elterngröße (pw, ph).
fn layout_rect(anchors: &str, margins: &str, size: &str, pw: i32, ph: i32) -> Rect {
    let a: Vec<i32> = nums(anchors);
    let m = nums(margins);
    let s = nums(size);
    let axis = |l: i32, r: i32, ml: i32, mr: i32, b: i32, w: i32| match (l, r) {
        (1, 0) => (ml, b),
        (0, 1) => (w - mr - b, b),
        (1, 1) => (ml, w - ml - mr),
        _ => (ml + (w - (ml + b + mr)) / 2, b),
    };
    let (x, w) = axis(a[0], a[2], m[0], m[2], s[0], pw);
    let (y, h) = axis(a[1], a[3], m[1], m[3], s[1], ph);
    Rect::new(x, y, w, h)
}

#[test]
fn control_lands_at_new_rect_for_all_anchors() {
    let parent = Rect::new(100, 50, 200, 80);
    let old = Rect::new(110, 60, 20, 20);
    let new = Rect::new(150, 70, 30, 25);
    for anchors in ["1,1,0,0", "0,1,1,0", "1,1,1,1", "0,0,0,0", "1,0,1,1"] {
        let mut el = ctl(anchors);
        assert_eq!(place(&mut el, parent, old, new), Ok(true));
        let (a, m, s) = pi(&el);
        assert_eq!(a, anchors);
        assert_eq!(m, "50,20,120,35");
        let r = layout_rect(&a, &m, &s, parent.w, parent.h);
        assert_eq!(
            Rect::new(r.x + parent.x, r.y + parent.y, r.w, r.h),
            new,
            "{anchors}"
        );
    }
    let mut el = ctl("1,1,0,0");
    assert_eq!(place(&mut el, parent, old, old), Ok(false));
}

#[test]
fn items_move_by_margins_and_refuse_resize() {
    let mut it = Element::new("item").attr("class", "LayoutContainer");
    let r = Rect::new(0, 20, 100, 30);
    let p = Rect::new(0, 0, 100, 100);
    assert_eq!(
        place(&mut it, p, r, Rect::new(0, 25, 100, 30)),
        Err("info.item_margins")
    );
    edit::set_value(
        &mut it,
        &PropKey::value("AlignmentMargins"),
        Some("0,0,0,10"),
    );
    assert_eq!(place(&mut it, p, r, Rect::new(0, 25, 100, 30)), Ok(true));
    assert_eq!(
        edit::get_value(&it, &PropKey::value("AlignmentMargins")).as_deref(),
        Some("0,5,0,5")
    );
    assert_eq!(
        place(&mut it, p, r, Rect::new(0, 20, 90, 30)),
        Err("info.item_size")
    );
    let mut root = Element::new("layout");
    assert_eq!(
        place(&mut root, r, r, Rect::new(1, 20, 100, 30)),
        Err("info.root_move")
    );
}

#[test]
fn snapping_guides_and_grid() {
    let (xs, ys) = guides(&[Rect::new(50, 40, 20, 10)]);
    assert_eq!(xs, [50, 60, 70]);
    assert_eq!(ys, [40, 45, 50]);
    // Mitte 52 → 50 (näher als die rechte Kante 67 → 70), oben 41 → 40
    let r = Rect::new(37, 41, 30, 10);
    assert_eq!(
        snap_move(r, (0, 0), &xs, &ys, false),
        ((-2, -1), (Some(50), Some(40)))
    );
    // weit weg: Raster
    let r = Rect::new(201, 203, 10, 10);
    assert_eq!(
        snap_move(r, (0, 0), &xs, &ys, true),
        ((-1, 1), (None, None))
    );
    assert_eq!(
        snap_move(r, (0, 0), &xs, &ys, false),
        ((0, 0), (None, None))
    );
    // Größe am Griff rechts unten: Kanten rasten an 70/50
    let (n, g) = resize(Rect::new(10, 10, 20, 20), 4, (38, 18), &xs, &ys, false);
    assert_eq!((n, g), (Rect::new(10, 10, 60, 40), (Some(70), Some(50))));
    // links über die rechte Kante hinaus: Breite 0
    let (n, _) = resize(Rect::new(10, 10, 20, 20), 0, (50, 0), &[], &[], false);
    assert_eq!(n, Rect::new(30, 10, 0, 20));
    assert_eq!(handles(Rect::new(0, 0, 10, 20))[4], (10, 20));
}

#[test]
fn align_and_distribute() {
    let rs = [
        Rect::new(10, 10, 10, 10),
        Rect::new(40, 30, 20, 10),
        Rect::new(100, 5, 10, 30),
    ];
    let x = |v: Vec<Rect>| v.iter().map(|r| r.x).collect::<Vec<_>>();
    let y = |v: Vec<Rect>| v.iter().map(|r| r.y).collect::<Vec<_>>();
    assert_eq!(x(align(&rs, Align::Left)), [10, 10, 10]);
    assert_eq!(x(align(&rs, Align::Right)), [100, 90, 100]);
    assert_eq!(y(align(&rs, Align::Top)), [5, 5, 5]);
    assert_eq!(y(align(&rs, Align::Bottom)), [30, 30, 10]);
    assert_eq!(x(align(&rs, Align::HCenter)), [55, 50, 55]);
    assert_eq!(y(align(&rs, Align::VCenter)), [17, 17, 7]);
    // 10…110, Breiten 40 → 60 frei, zwei Lücken zu 30
    assert_eq!(x(align(&rs, Align::DistributeH)), [10, 50, 100]);
    assert_eq!(align(&rs[..2], Align::DistributeH), rs[..2].to_vec());
}
