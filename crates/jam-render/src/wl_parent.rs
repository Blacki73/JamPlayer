//! Elternfenster für angebundene Fenster (`xdg_popup` unter Wayland, V6, Rückfrage 217).
//!
//! Einzige Ausnahme von `unsafe_code` in jam-render: winit 0.31 bietet
//! [`WindowAttributes::with_parent_window`] nur als `unsafe fn` an, weil es einen rohen
//! Fenstergriff annimmt, dessen Gültigkeit der Aufrufer zusichern muss. Kein eigener FFI-Code,
//! kein Zeigerzugriff; nur dieser eine Aufruf.
#![allow(unsafe_code)]

use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Window, WindowAttributes};

/// `attrs` mit dem Elternfenster `parent` (ein lebendes winit-Fenster dieser Ereignisschleife).
pub(crate) fn with_parent(attrs: WindowAttributes, parent: &dyn Window) -> WindowAttributes {
    let raw = parent.window_handle().ok().map(|h| h.as_raw());
    // SAFETY: Der Griff stammt aus `parent`, einem von derselben Ereignisschleife erzeugten,
    // noch offenen Fenster; winit wertet ihn nur beim Erzeugen des Kindfensters aus (Wayland:
    // Nachschlagen des Elternfensters über die Oberflächen-ID, unbekannte Griffe werden mit
    // `InvalidAttribute` abgelehnt). Die Fensterschicht erzeugt das Kind sofort, solange
    // `parent` geliehen ist, und schließt Kinder vor ihren Eltern (`close_popups_from`).
    unsafe { attrs.with_parent_window(raw) }
}
