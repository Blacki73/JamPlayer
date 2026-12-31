//! BUG-136 (Tests): gemeinsame Prüfung der Bildlaufleiste einer eigenen Liste – Leiste
//! sichtbar, Klick in die Bahn blättert eine Seite, Mausrad drei Zeilen, Schieber ziehen bis
//! ans Ende, Loslassen beendet das Ziehen; ein Klick auf die Leiste wählt keine Zeile.

use jam_render::window::{PointerButton, PointerEvent};
use jam_render::Rect;
use jam_ui::listbar::{geometry, WHEEL_ROWS};

/// `f(Some(ev))` gibt das Ereignis an das Fenster, `f(None)` fragt nur; beides liefert den
/// Bildlauf (erste sichtbare Zeile). `view`: Rechteck der Liste, `rows` sichtbare Zeilen,
/// `total` alle Zeilen (mehr als `rows`).
pub fn exercise(
    view: Rect,
    rows: usize,
    total: usize,
    f: &mut dyn FnMut(Option<PointerEvent>) -> usize,
) {
    assert!(total > rows, "Liste muss überlaufen");
    let max = total - rows;
    assert_eq!(f(None), 0);
    let (track, thumb) = geometry(view, 0, rows, total).expect("Leiste sichtbar");
    // Klick in die Bahn unter dem Schieber: eine Seite weiter
    let below = (track.x + track.w / 2, track.bottom() - 2);
    assert!(below.1 > thumb.bottom());
    f(Some(PointerEvent::Pressed(
        below.0,
        below.1,
        PointerButton::Left,
    )));
    let s = f(Some(PointerEvent::Released(
        below.0,
        below.1,
        PointerButton::Left,
    )));
    assert_eq!(s, rows.min(max), "Seite weiter");
    // Mausrad über der Liste: drei Zeilen zurück
    let s = f(Some(PointerEvent::Wheel(view.x + 20, view.y + 20, 1.0)));
    assert_eq!(
        s,
        rows.min(max).saturating_sub(WHEEL_ROWS as usize),
        "Mausrad"
    );
    // Schieber bis ans Ende ziehen
    let (_, thumb) = geometry(view, s, rows, total).unwrap();
    let (gx, gy) = (thumb.x + thumb.w / 2, thumb.y + thumb.h / 2);
    f(Some(PointerEvent::Pressed(gx, gy, PointerButton::Left)));
    f(Some(PointerEvent::Moved(gx, gy + view.h * 2)));
    let s = f(Some(PointerEvent::Released(
        gx,
        gy + view.h * 2,
        PointerButton::Left,
    )));
    assert_eq!(s, max, "gezogen bis ans Ende");
    // danach zieht Bewegen nicht mehr
    assert_eq!(f(Some(PointerEvent::Moved(gx, view.y))), max);
}
