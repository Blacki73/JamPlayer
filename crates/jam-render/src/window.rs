//! Fensterschicht mit `winit` und `softbuffer` (Testversion T1, `docs/PLAN.md` §3).
//!
//! Ein randloses Fenster zeigt den Inhalt eines [`WindowContent`]. Festlegungen von JamPlayer
//! (kein AIMP-Verhalten, Rückfrage 128):
//! - Position wählt die Fensterverwaltung; der Titel kommt vom Inhalt.
//! - DPI ist fest 100 %: alle Größen sind physische Pixel, der Skalierungsfaktor wird nicht
//!   beachtet.
//! - Neu gezeichnet wird nur bei `RedrawRequested` (Expose), nach einer Größenänderung und wenn
//!   [`WindowContent::tick`] eine Änderung meldet (Takt [`WindowContent::tick_interval`]). Ein
//!   neues Layout gibt es nur bei geänderter Größe oder geändertem Inhalt; sonst wird der letzte
//!   Rahmen erneut übergeben.
//! - Durchsichtigkeit: Das Fenster wird mit `with_transparent(true)` erzeugt. Unter X11 wählt
//!   winit dann ein ARGB-Visual (Tiefe 32). softbuffer übergibt das obere Byte als Alpha, ein
//!   Compositor erwartet vormultiplizierte Werte, wie [`Surface::to_frame`] sie liefert. Ohne
//!   Compositor erscheinen durchsichtige Pixel schwarz.
//! - Wayland: softbuffer 0.4 benutzt `Xrgb8888`, Alpha wird also ignoriert. Durchsichtige Pixel
//!   erscheinen dort schwarz (Einschränkung, Risiko R4).

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::Surface;

/// Inhalt eines Fensters (z. B. ein Formular der Skin-Engine).
pub trait WindowContent {
    /// Fenstertitel (für Fensterverwaltung und Taskleiste; das Fenster ist randlos).
    fn title(&self) -> String;
    /// Anfangsgröße in Pixeln.
    fn initial_size(&self) -> (u32, u32);
    /// Mindestgröße in Pixeln.
    fn min_size(&self) -> (u32, u32);
    /// Höchstgröße je Richtung (`None` = unbegrenzt).
    fn max_size(&self) -> (Option<u32>, Option<u32>);
    /// Layout für `size` und Zeichnen; `None`, wenn kein Bildpuffer dieser Größe möglich ist.
    fn render(&mut self, size: (u32, u32)) -> Option<Surface>;
    /// Takt für [`WindowContent::tick`] (z. B. 100 ms für Zeitanzeigen); `None` = kein Takt,
    /// das Fenster wartet nur auf Ereignisse.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }
    /// Wird im Takt aufgerufen. `true` = der Inhalt hat sich geändert, neu zeichnen (mit neuem
    /// Layout); `false` = nichts tun.
    fn tick(&mut self) -> bool {
        false
    }
}

/// Größe auf Mindest- und Höchstgröße begrenzen.
pub fn clamp_size(
    size: (u32, u32),
    min: (u32, u32),
    max: (Option<u32>, Option<u32>),
) -> (u32, u32) {
    let one = |v: u32, lo: u32, hi: Option<u32>| {
        let v = hi.map_or(v, |h| v.min(h.max(lo)));
        v.max(lo).max(1)
    };
    (one(size.0, min.0, max.0), one(size.1, min.1, max.1))
}

/// Rahmen für ein Fenster der Größe `window`: der Rahmen des Inhalts oben links, der Rest
/// durchsichtig (0), falls das Fenster größer ist als der Inhalt; sonst abgeschnitten.
pub fn fit_frame(frame: &[u32], size: (u32, u32), window: (u32, u32)) -> Vec<u32> {
    if size == window {
        return frame.to_vec();
    }
    let (w, h) = (window.0 as usize, window.1 as usize);
    let (fw, fh) = (size.0 as usize, size.1 as usize);
    let mut out = vec![0u32; w * h];
    let cw = w.min(fw);
    for y in 0..h.min(fh) {
        out[y * w..y * w + cw].copy_from_slice(&frame[y * fw..y * fw + cw]);
    }
    out
}

/// Fehler der Fensterschicht.
#[derive(Debug)]
pub struct WindowError(pub String);

impl std::fmt::Display for WindowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WindowError {}

fn err(what: &str, e: impl std::fmt::Display) -> WindowError {
    WindowError(format!("{what}: {e}"))
}

struct Open {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    /// Letzter Rahmen: Layoutgröße und Pixel.
    frame: Option<((u32, u32), Vec<u32>)>,
}

struct App<C: WindowContent> {
    content: C,
    /// Nächster Aufruf von `tick`.
    next_tick: Option<Instant>,
    open: Option<Open>,
    error: Option<WindowError>,
}

impl<C: WindowContent> App<C> {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<Open, WindowError> {
        let min = self.content.min_size();
        let max = self.content.max_size();
        let (w, h) = clamp_size(self.content.initial_size(), min, max);
        let mut attrs = Window::default_attributes()
            .with_title(self.content.title())
            .with_decorations(false)
            .with_transparent(true)
            .with_inner_size(PhysicalSize::new(w, h))
            .with_min_inner_size(PhysicalSize::new(min.0.max(1), min.1.max(1)));
        if max.0.is_some() || max.1.is_some() {
            let hi = clamp_size((u32::MAX, u32::MAX), min, max);
            attrs = attrs.with_max_inner_size(PhysicalSize::new(hi.0, hi.1));
        }
        let window = Rc::new(el.create_window(attrs).map_err(|e| err("Fenster", e))?);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| err("softbuffer", e))?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| err("softbuffer", e))?;
        Ok(Open {
            window,
            surface,
            frame: None,
        })
    }

    fn draw(&mut self) -> Result<(), WindowError> {
        let Some(open) = self.open.as_mut() else {
            return Ok(());
        };
        let ws = open.window.inner_size();
        let window = (ws.width.max(1), ws.height.max(1));
        let size = clamp_size(window, self.content.min_size(), self.content.max_size());
        if open.frame.as_ref().map(|(s, _)| *s) != Some(size) {
            let surface = self
                .content
                .render(size)
                .ok_or_else(|| WindowError(format!("Größe {}×{} zu groß", size.0, size.1)))?;
            open.frame = Some((size, surface.to_frame()));
        }
        let Some((size, frame)) = &open.frame else {
            return Ok(());
        };
        let (Some(nw), Some(nh)) = (NonZeroU32::new(window.0), NonZeroU32::new(window.1)) else {
            return Ok(());
        };
        open.surface
            .resize(nw, nh)
            .map_err(|e| err("softbuffer", e))?;
        let mut buffer = open
            .surface
            .buffer_mut()
            .map_err(|e| err("softbuffer", e))?;
        buffer.copy_from_slice(&fit_frame(frame, *size, window));
        buffer.present().map_err(|e| err("softbuffer", e))?;
        Ok(())
    }
}

impl<C: WindowContent> ApplicationHandler for App<C> {
    /// Takt (Testversion T2): nach Ablauf `tick`; bei Änderung den Rahmen verwerfen und neu
    /// zeichnen. Ohne Takt wartet die Schleife nur auf Ereignisse.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(interval) = self.content.tick_interval() else {
            el.set_control_flow(ControlFlow::Wait);
            return;
        };
        let now = Instant::now();
        if self.next_tick.is_none_or(|t| now >= t) {
            if self.content.tick() {
                if let Some(o) = self.open.as_mut() {
                    o.frame = None;
                    o.window.request_redraw();
                }
            }
            self.next_tick = Some(now + interval);
        }
        if let Some(t) = self.next_tick {
            el.set_control_flow(ControlFlow::WaitUntil(t));
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        match self.open(el) {
            Ok(o) => {
                o.window.request_redraw();
                self.open = Some(o);
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => el.exit(),
            WindowEvent::Resized(_) => {
                if let Some(o) = &self.open {
                    o.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.error = Some(e);
                    el.exit();
                }
            }
            _ => {}
        }
    }
}

/// Öffnet ein Fenster für `content` und kehrt zurück, wenn es geschlossen wird.
pub fn run<C: WindowContent>(content: C) -> Result<(), WindowError> {
    let event_loop = EventLoop::new().map_err(|e| err("Ereignisschleife", e))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        content,
        next_tick: None,
        open: None,
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| err("Ereignisschleife", e))?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
