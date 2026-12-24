//! Vorläufige Terminal-Oberfläche (ohne Skin), bis die Skin-Engine steht (Phase 5).
//!
//! Zustand und Tastenlogik sind vom Terminal getrennt ([`Tui::handle_key`], [`Tui::draw`]) und
//! damit ohne Terminal testbar.

use std::time::{Duration, Instant};

use jam_core::PlayerState;
use jam_playlist::{ItemRef, PlaylistId, Repeat};
use jam_session::Session;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, LineGauge, Paragraph, Row, Table, TableState, Tabs};
use ratatui::Frame;

use crate::i18n::{tr, trf};

#[path = "tuidlg.rs"]
mod dlg;

const SEEK_STEP: Duration = Duration::from_secs(5);
const MESSAGE_TIME: Duration = Duration::from_secs(3);

pub struct Tui {
    /// Angezeigte Playlist.
    shown: Option<PlaylistId>,
    table: TableState,
    search: Option<String>,
    message: Option<(String, Instant)>,
    /// S4 (W8): offener Dialog (Hilfe, Menü, Eingabezeile)
    dialog: Option<dlg::Dialog>,
    pub quit: bool,
}

fn fmt_time(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl Tui {
    pub fn new(session: &Session) -> Self {
        let shown = session
            .now_playing()
            .map(|n| n.0.playlist)
            .or_else(|| session.nav.current().map(|c| c.playlist))
            .or_else(|| session.playlists.active());
        let mut t = Self {
            shown,
            table: TableState::default(),
            search: None,
            message: None,
            dialog: None,
            quit: false,
        };
        t.table.select(Some(0));
        t.goto_playing(session);
        t
    }

    fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), Instant::now()));
    }

    fn len(&self, s: &Session) -> usize {
        self.shown
            .and_then(|id| s.playlists.get(id))
            .map_or(0, |p| p.len())
    }

    pub fn cursor(&self) -> usize {
        self.table.selected().unwrap_or(0)
    }

    fn set_cursor(&mut self, i: usize, s: &Session) {
        let n = self.len(s);
        self.table
            .select(Some(if n == 0 { 0 } else { i.min(n - 1) }));
    }

    fn cursor_item(&self, s: &Session) -> Option<ItemRef> {
        let id = self.shown?;
        let e = s.playlists.get(id)?.entries().get(self.cursor())?;
        Some(ItemRef {
            playlist: id,
            entry: e.id,
        })
    }

    fn goto_playing(&mut self, s: &Session) {
        let Some(item) = s.now_playing().map(|n| n.0).or_else(|| s.nav.current()) else {
            return;
        };
        if let Some(i) = s
            .playlists
            .get(item.playlist)
            .and_then(|p| p.index_of(item.entry))
        {
            self.shown = Some(item.playlist);
            self.set_cursor(i, s);
        }
    }

    /// Springt zum ersten Treffer ab `from` (zyklisch).
    fn find(&mut self, s: &Session, from: usize) -> bool {
        let (Some(id), Some(q)) = (self.shown, self.search.as_deref()) else {
            return false;
        };
        let Some(list) = s.playlists.get(id) else {
            return false;
        };
        let hits: Vec<usize> = list
            .search(q)
            .into_iter()
            .filter_map(|e| list.index_of(e))
            .collect();
        let next = hits
            .iter()
            .find(|i| **i >= from)
            .or_else(|| hits.first())
            .copied();
        match next {
            Some(i) => {
                self.set_cursor(i, s);
                true
            }
            None => false,
        }
    }

    fn switch_playlist(&mut self, s: &Session, delta: isize) {
        let all = s.playlists.all();
        if all.is_empty() {
            return;
        }
        let cur = self
            .shown
            .and_then(|id| all.iter().position(|p| p.id == id))
            .unwrap_or(0) as isize;
        let n = all.len() as isize;
        self.shown = Some(all[((cur + delta) % n + n) as usize % all.len()].id);
        self.set_cursor(0, s);
    }

    pub fn handle_key(&mut self, s: &mut Session, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        // S4 (W8): Funktionstasten und offene Dialoge (nicht während der Suche)
        if self.search.is_none() && self.dialog_key(s, key) {
            return;
        }
        // Suchzeile
        if let Some(q) = self.search.as_mut() {
            match key.code {
                KeyCode::Esc => self.search = None,
                KeyCode::Enter => {
                    self.search = None;
                }
                KeyCode::Backspace => {
                    q.pop();
                    let found = self.find(s, 0);
                    if !found {
                        self.say(tr("tui.no_hits"));
                    }
                }
                KeyCode::F(3) => {
                    let from = self.cursor() + 1;
                    self.find(s, from);
                }
                KeyCode::Char(c) if !ctrl => {
                    q.push(c);
                    let from = self.cursor();
                    if !self.find(s, from) {
                        self.say(tr("tui.no_hits"));
                    }
                }
                _ => {}
            }
            return;
        }
        let page = 10;
        match key.code {
            KeyCode::Char('c') | KeyCode::Char('q') if ctrl => self.quit = true,
            KeyCode::F(10) => self.quit = true,
            KeyCode::Up => self.set_cursor(self.cursor().saturating_sub(1), s),
            KeyCode::Down => self.set_cursor(self.cursor() + 1, s),
            KeyCode::PageUp => self.set_cursor(self.cursor().saturating_sub(page), s),
            KeyCode::PageDown => self.set_cursor(self.cursor() + page, s),
            KeyCode::Home => self.set_cursor(0, s),
            KeyCode::End => self.set_cursor(usize::MAX, s),
            KeyCode::Tab => self.switch_playlist(s, 1),
            KeyCode::BackTab => self.switch_playlist(s, -1),
            KeyCode::Enter => {
                if let Some(item) = self.cursor_item(s) {
                    if !s.play_item(item) {
                        self.say(tr("tui.not_playable"));
                    }
                }
            }
            KeyCode::Char(' ') => s.toggle_pause(),
            KeyCode::Char('n') => {
                s.next_track();
            }
            KeyCode::Char('b') => {
                s.previous_track();
            }
            KeyCode::Char('x') => s.stop(),
            KeyCode::Right => s.seek(s.position() + SEEK_STEP),
            KeyCode::Left => s.seek(s.position().saturating_sub(SEEK_STEP)),
            KeyCode::Char('+') | KeyCode::Char('=') => {
                let p = s.player();
                p.set_volume((p.volume() + 0.05).min(1.0));
            }
            KeyCode::Char('-') => {
                let p = s.player();
                p.set_volume((p.volume() - 0.05).max(0.0));
            }
            KeyCode::Char('q') => {
                if let Some(item) = self.cursor_item(s) {
                    if !s.nav.dequeue(item) {
                        s.nav.enqueue(item);
                    }
                    s.refresh();
                    self.set_cursor(self.cursor() + 1, s);
                }
            }
            KeyCode::Char('r') => {
                let mut m = s.nav.mode();
                m.repeat = match m.repeat {
                    Repeat::Off => Repeat::Playlist,
                    Repeat::Playlist => Repeat::Track,
                    Repeat::Track => Repeat::Off,
                };
                s.nav.set_mode(m);
                s.refresh();
            }
            KeyCode::Char('z') => {
                let mut m = s.nav.mode();
                m.shuffle = !m.shuffle;
                s.nav.set_mode(m);
                s.refresh();
            }
            KeyCode::Char('k') => {
                s.nav.stop_after_current = !s.nav.stop_after_current;
                s.refresh();
            }
            KeyCode::Char('l') => {
                if let Some(id) = self.shown {
                    if let Ok(p) = s.playlists.get_mut(id) {
                        let locked = !p.is_locked();
                        p.set_locked(locked);
                        self.say(if locked {
                            tr("tui.locked")
                        } else {
                            tr("tui.unlocked")
                        });
                    }
                }
            }
            KeyCode::Delete => self.remove_entry(s),
            KeyCode::Char('m') => {
                if s.add_bookmark(None) {
                    self.say(trf("tui.bookmark", &[("time", &fmt_time(s.position()))]));
                }
            }
            KeyCode::Char('g') => self.goto_playing(s),
            // S4 (W8): F3 öffnet die Suche (in der Suche: nächster Treffer)
            KeyCode::Char('/') | KeyCode::F(3) => self.search = Some(String::new()),
            _ => {}
        }
    }

    pub fn draw(&mut self, f: &mut Frame, s: &Session) {
        let [tabs_area, list_area, status_area, help_area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(4),
            Constraint::Length(1),
        ])
        .areas(f.area());

        // Registerkarten
        let all = s.playlists.all();
        let titles: Vec<String> = all
            .iter()
            .map(|p| {
                if p.is_locked() {
                    format!("{} [{}]", p.name, tr("tui.locked_mark"))
                } else {
                    p.name.clone()
                }
            })
            .collect();
        let sel = self
            .shown
            .and_then(|id| all.iter().position(|p| p.id == id));
        f.render_widget(
            Tabs::new(titles)
                .select(sel)
                .highlight_style(Style::new().add_modifier(Modifier::REVERSED)),
            tabs_area,
        );

        // Liste
        let playing = s.now_playing().map(|n| n.0);
        let rows: Vec<Row> = self
            .shown
            .and_then(|id| s.playlists.get(id))
            .map(|list| {
                list.entries()
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        let item = ItemRef {
                            playlist: list.id,
                            entry: e.id,
                        };
                        let mark = if Some(item) == playing { "▶" } else { "" };
                        let queue = s
                            .nav
                            .queue_position(item)
                            .map(|q| format!("[{q}] "))
                            .unwrap_or_default();
                        let row = Row::new(vec![
                            Cell::from(mark),
                            Cell::from(format!("{}.", i + 1)),
                            Cell::from(format!("{queue}{}", e.display_name())),
                            Cell::from(
                                Line::from(e.duration.map(fmt_time).unwrap_or_default())
                                    .right_aligned(),
                            ),
                        ]);
                        if Some(item) == playing {
                            row.bold()
                        } else {
                            row
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let total = self
            .shown
            .and_then(|id| s.playlists.get(id))
            .map(|p| {
                format!(
                    " {} ",
                    trf(
                        "tui.entries",
                        &[
                            ("n", &p.len().to_string()),
                            ("time", &fmt_time(p.total_duration()))
                        ]
                    )
                )
            })
            .unwrap_or_default();
        let table = Table::new(
            rows,
            [
                Constraint::Length(1),
                Constraint::Length(5),
                Constraint::Fill(1),
                Constraint::Length(8),
            ],
        )
        .block(Block::bordered().title_bottom(Line::from(total).right_aligned()))
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        f.render_stateful_widget(table, list_area, &mut self.table);

        // Wiedergabe
        let (name, pos, dur) = match s.now_playing() {
            Some((_, info)) => (playing_name(s, info), s.position(), info.duration),
            None => ("—".into(), Duration::ZERO, None),
        };
        let state = match s.state() {
            PlayerState::Playing => "▶",
            PlayerState::Paused => "⏸",
            PlayerState::Stopped => "■",
        };
        let ratio = dur.filter(|d| !d.is_zero()).map_or(0.0, |d| {
            (pos.as_secs_f64() / d.as_secs_f64()).clamp(0.0, 1.0)
        });
        let mode = s.nav.mode();
        let flags = format!(
            "{}{}",
            trf(
                "tui.flags",
                &[
                    (
                        "volume",
                        &format!("{:>3}", (s.player().volume() * 100.0).round())
                    ),
                    (
                        "repeat",
                        match mode.repeat {
                            Repeat::Off => tr("tui.off"),
                            Repeat::Track => tr("tui.repeat.track"),
                            Repeat::Playlist => tr("tui.repeat.playlist"),
                        }
                    ),
                    (
                        "shuffle",
                        if mode.shuffle {
                            tr("tui.on")
                        } else {
                            tr("tui.off")
                        }
                    ),
                ]
            ),
            if s.nav.stop_after_current {
                format!("  ·  {}", tr("tui.stop_after"))
            } else {
                String::new()
            }
        );
        let block = Block::bordered().title(format!(" {state} {name} "));
        let inner = block.inner(status_area);
        f.render_widget(block, status_area);
        let [gauge_area, flags_area] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(inner);
        f.render_widget(
            LineGauge::default().ratio(ratio).label(format!(
                "{} / {}",
                fmt_time(pos),
                dur.map(fmt_time).unwrap_or_else(|| "?".into())
            )),
            gauge_area,
        );
        f.render_widget(Paragraph::new(flags), flags_area);

        // Fußzeile: Suche, Meldung oder Tastenhilfe
        if self
            .message
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() > MESSAGE_TIME)
        {
            self.message = None;
        }
        let footer = if let Some(l) = self.input_line() {
            l
        } else if let Some(q) = &self.search {
            Line::from(vec![
                Span::raw(format!("{}: ", tr("tui.search"))).bold(),
                Span::raw(q.clone()),
                Span::raw("▏"),
            ])
        } else if let Some((m, _)) = &self.message {
            Line::from(m.clone()).bold()
        } else {
            // S4 (W8): Funktionstasten, passend zur Breite
            dlg::footer(help_area.width)
        };
        f.render_widget(Paragraph::new(footer), help_area);
        self.draw_dialog(f, list_area);
    }
}

/// Name des laufenden Titels. S3 (BUG-063): bei Sendern wie in der Skin-Oberfläche
/// „Interpret – Titel“ aus dem Strom (`StreamTitle`), daneben der Sender; ohne Titel im Strom
/// der Sender bzw. der Name des Eintrags.
fn playing_name(s: &Session, info: &jam_core::TrackInfo) -> String {
    let entry = s
        .now_playing_entry()
        .map(|e| e.display_name())
        .unwrap_or_else(|| info.display_name());
    let Some(st) = crate::radio::status_of(info) else {
        return entry;
    };
    let station = st.station.clone().unwrap_or(entry);
    if st.stream_title.is_none() {
        return station;
    }
    let song = match (&st.artist, &st.title) {
        (Some(a), Some(t)) if !a.is_empty() => format!("{a} – {t}"),
        (_, Some(t)) => t.clone(),
        _ => st.stream_title.clone().unwrap_or_default(),
    };
    format!("{song}  ·  {station}")
}

/// Startet die Oberfläche im Terminal, bis der Benutzer beendet oder die Wiedergabe endet und
/// der Benutzer danach beendet.
pub fn run(
    session: &mut Session,
    mut desktop: Option<crate::desktop::Desktop>,
) -> Result<(), String> {
    let mut terminal = ratatui::init();
    let mut tui = Tui::new(session);
    let result = (|| -> Result<(), String> {
        while !tui.quit {
            // R3 (BUG-057): SIGTERM/SIGHUP wie Beenden (Strg+C ist im Terminal eine Taste)
            tui.quit |= crate::signals::requested();
            if tui.quit {
                break;
            }
            while session.poll_one().is_some() {}
            // MPRIS (U1); „Raise“ hat im Terminal keine Wirkung
            if let Some(d) = desktop.as_mut() {
                let out = d.pump(Some(session), true);
                if !out.open.is_empty() {
                    crate::desktop::open_in_session(session, &out.open);
                }
                tui.quit |= out.quit;
            }
            terminal
                .draw(|f| tui.draw(f, session))
                .map_err(|e| e.to_string())?;
            if event::poll(Duration::from_millis(50)).map_err(|e| e.to_string())? {
                if let Event::Key(key) = event::read().map_err(|e| e.to_string())? {
                    tui.handle_key(session, key);
                }
            }
        }
        Ok(())
    })();
    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_playlist::Entry;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn setup() -> (Session, jam_audio::OutputPipe) {
        let (player, pipe) = Player::offline(AudioSpec::new(44_100, 2));
        let mut s = Session::new(player, 1);
        let a = s.playlists.create("Rock");
        s.playlists.create("Jazz");
        s.playlists
            .get_mut(a)
            .unwrap()
            .add(["Eins", "Zwei", "Drei", "Zweiundzwanzig"].map(|t| Entry {
                title: Some(t.into()),
                duration: Some(Duration::from_secs(61)),
                ..Entry::file(format!("/nicht/da/{t}.flac"))
            }))
            .unwrap();
        (s, pipe)
    }

    fn screen(t: &mut Tui, s: &Session) -> String {
        let mut term = Terminal::new(TestBackend::new(100, 16)).unwrap();
        term.draw(|f| t.draw(f, s)).unwrap();
        let buf = term.backend().buffer().clone();
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// S3 (BUG-063): Sender aus einer Playlist – die Statuszeile zeigt „Interpret – Titel“
    /// aus dem Strom und daneben den Sender; der Titelwechsel im Strom erscheint sofort.
    /// Eigener ICY-Server auf 127.0.0.1.
    #[test]
    fn stream_title_and_station_in_status() {
        let url = crate::radio::test_icy_server();
        let (mut s, _radio) = crate::radio::test_radio_session();
        let list = s.playlists.create("Radio");
        let ids = s
            .playlists
            .get_mut(list)
            .unwrap()
            .add([Entry::url(&url)])
            .unwrap();
        assert!(s.play_item(ItemRef {
            playlist: list,
            entry: ids[0],
        }));
        let mut t = Tui::new(&s);
        let start = Instant::now();
        let mut seen = Vec::new();
        while seen.len() < 2 {
            assert!(
                start.elapsed() < Duration::from_secs(25),
                "{seen:?}\n{}",
                screen(&mut t, &s)
            );
            s.poll();
            let sc = screen(&mut t, &s);
            for want in ["Band – Eins  ·  Testsender", "Band – Zwei  ·  Testsender"] {
                if sc.contains(want) && !seen.contains(&want) {
                    seen.push(want);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            seen,
            ["Band – Eins  ·  Testsender", "Band – Zwei  ·  Testsender"]
        );
        s.stop();
    }

    fn typed(t: &mut Tui, s: &mut Session, text: &str) {
        for c in text.chars() {
            t.handle_key(s, key(KeyCode::Char(c)));
        }
    }

    /// Eingabezeile leeren (Strg+U), `text` eingeben, Enter.
    fn answer(t: &mut Tui, s: &mut Session, text: &str) {
        t.handle_key(s, KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        typed(t, s, text);
        t.handle_key(s, key(KeyCode::Enter));
    }

    fn names(s: &Session) -> Vec<String> {
        s.playlists.all().iter().map(|p| p.name.clone()).collect()
    }

    fn shown_titles(t: &Tui, s: &Session) -> Vec<String> {
        s.playlists
            .get(t.shown.unwrap())
            .unwrap()
            .entries()
            .iter()
            .map(|e| e.display_name())
            .collect()
    }

    /// S4 (W8): Funktionstasten – F7 neue Playlist, F2 Umbenennen, Speichern unter (M3U und
    /// XSPF), Laden, Schließen; F4 Hinzufügen (Datei, Ordner, Adresse; Tab ergänzt Pfade), F8
    /// Entfernen, F5 Sortieren, F1 Hilfe. Alle Dateien im eigenen Testordner.
    #[test]
    fn function_keys_manage_playlists_and_entries() {
        let dir = std::env::temp_dir().join(format!("jam-s4-tui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ordner/unter")).unwrap();
        for f in ["einzeln.wav", "ordner/b.wav", "ordner/unter/a.wav"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let d = format!("{}/", dir.display());
        let (mut s, _p) = setup();
        let mut t = Tui::new(&s);
        // F7: neue Playlist mit vorgeschlagenem Namen, angezeigt
        t.handle_key(&mut s, key(KeyCode::F(7)));
        assert!(screen(&mut t, &s).contains("Name der neuen Playlist: Neue Playlist"));
        t.handle_key(&mut s, key(KeyCode::Enter));
        assert_eq!(names(&s), ["Rock", "Jazz", "Neue Playlist"]);
        assert_eq!(
            s.playlists.get(t.shown.unwrap()).unwrap().name,
            "Neue Playlist"
        );
        // F2 → 4 Umbenennen
        t.handle_key(&mut s, key(KeyCode::F(2)));
        assert!(screen(&mut t, &s).contains("Speichern unter"));
        t.handle_key(&mut s, key(KeyCode::Char('4')));
        answer(&mut t, &mut s, "Mix");
        assert_eq!(names(&s), ["Rock", "Jazz", "Mix"]);
        // F4: Datei (Tab ergänzt), Ordner (rekursiv), Adresse
        t.handle_key(&mut s, key(KeyCode::F(4)));
        typed(&mut t, &mut s, &format!("{d}ein"));
        t.handle_key(&mut s, key(KeyCode::Tab));
        assert!(
            screen(&mut t, &s).contains("einzeln.wav"),
            "{}",
            screen(&mut t, &s)
        );
        t.handle_key(&mut s, key(KeyCode::Enter));
        t.handle_key(&mut s, key(KeyCode::F(4)));
        typed(&mut t, &mut s, &format!("{d}or"));
        t.handle_key(&mut s, key(KeyCode::Tab));
        t.handle_key(&mut s, key(KeyCode::Enter));
        t.handle_key(&mut s, key(KeyCode::F(4)));
        answer(&mut t, &mut s, "http://127.0.0.1:9/strom");
        assert_eq!(
            shown_titles(&t, &s),
            ["einzeln.wav", "b.wav", "a.wav", "http://127.0.0.1:9/strom"]
        );
        // F8 entfernt den Eintrag unter dem Cursor
        t.set_cursor(3, &s);
        t.handle_key(&mut s, key(KeyCode::F(8)));
        assert_eq!(shown_titles(&t, &s), ["einzeln.wav", "b.wav", "a.wav"]);
        // F5 → nach Dateiname
        t.handle_key(&mut s, key(KeyCode::F(5)));
        t.handle_key(&mut s, key(KeyCode::Down));
        t.handle_key(&mut s, key(KeyCode::Down));
        t.handle_key(&mut s, key(KeyCode::Down));
        t.handle_key(&mut s, key(KeyCode::Enter));
        assert_eq!(shown_titles(&t, &s), ["a.wav", "b.wav", "einzeln.wav"]);
        // F2 → 3 Speichern unter (M3U und XSPF)
        for ext in ["m3u", "xspf"] {
            t.handle_key(&mut s, key(KeyCode::F(2)));
            t.handle_key(&mut s, key(KeyCode::Char('3')));
            answer(&mut t, &mut s, &format!("{d}mix.{ext}"));
            assert!(dir.join(format!("mix.{ext}")).is_file(), "{ext}");
        }
        // F2 → 5 Schließen: die vorige wird angezeigt
        t.handle_key(&mut s, key(KeyCode::F(2)));
        t.handle_key(&mut s, key(KeyCode::Char('5')));
        assert_eq!(names(&s), ["Rock", "Jazz"]);
        assert_eq!(s.playlists.get(t.shown.unwrap()).unwrap().name, "Jazz");
        // F2 → 2 Laden: M3U und XSPF als neue Playlists
        for ext in ["m3u", "xspf"] {
            t.handle_key(&mut s, key(KeyCode::F(2)));
            t.handle_key(&mut s, key(KeyCode::Char('2')));
            answer(&mut t, &mut s, &format!("{d}mix.{ext}"));
            assert_eq!(
                shown_titles(&t, &s),
                ["a.wav", "b.wav", "einzeln.wav"],
                "{ext}"
            );
        }
        assert_eq!(names(&s).len(), 4, "{:?}", names(&s));
        assert!(screen(&mut t, &s).contains("3 Einträge geladen"));
        // Esc bricht ab, F1 zeigt die Hilfe (jede Taste schließt sie)
        t.handle_key(&mut s, key(KeyCode::F(7)));
        t.handle_key(&mut s, key(KeyCode::Esc));
        assert_eq!(names(&s).len(), 4);
        t.handle_key(&mut s, key(KeyCode::F(1)));
        assert!(screen(&mut t, &s).contains("Warteschl."));
        t.handle_key(&mut s, key(KeyCode::Char('x')));
        assert!(!screen(&mut t, &s).contains("Warteschl."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// S4 (W8): Die Fußzeile zeigt alle Funktionstasten; breit mit vollen Beschriftungen,
    /// schmal gekürzt, nie breiter als das Terminal.
    #[test]
    fn footer_fits_width() {
        let text = |w: u16| -> String {
            dlg::footer(w)
                .spans
                .iter()
                .map(|s| s.content.to_string())
                .collect()
        };
        let wide = text(120);
        assert!(
            wide.contains("F2 Playlist") && wide.contains("F10 Ende"),
            "{wide}"
        );
        for w in [80u16, 60, 40, 24] {
            let t = text(w);
            assert!(t.chars().count() <= usize::from(w), "{w}: {t}");
            for k in ["F1", "F2", "F3", "F4", "F5", "F7", "F8", "F10"] {
                assert!(t.contains(k), "{w}: {t}");
            }
        }
        let (s, _p) = setup();
        let mut t = Tui::new(&s);
        assert!(screen(&mut t, &s).contains("F4 Hinzufügen"));
    }

    #[test]
    fn draws_tabs_entries_and_status() {
        let (s, _p) = setup();
        let mut t = Tui::new(&s);
        let sc = screen(&mut t, &s);
        assert!(sc.contains("Rock") && sc.contains("Jazz"), "{sc}");
        assert!(sc.contains("1."), "{sc}");
        assert!(sc.contains("Zweiundzwanzig"), "{sc}");
        assert!(sc.contains("1:01"), "{sc}");
        assert!(sc.contains("4 Einträge · 4:04"), "{sc}");
        assert!(sc.contains("Wiederholen: aus"), "{sc}");
    }

    #[test]
    fn keys_move_queue_search_delete_lock() {
        let (mut s, _p) = setup();
        let mut t = Tui::new(&s);
        t.handle_key(&mut s, key(KeyCode::Down));
        t.handle_key(&mut s, key(KeyCode::Down));
        assert_eq!(t.cursor(), 2);
        t.handle_key(&mut s, key(KeyCode::End));
        t.handle_key(&mut s, key(KeyCode::Down));
        assert_eq!(t.cursor(), 3, "bleibt am Ende");

        // Warteschlange
        t.handle_key(&mut s, key(KeyCode::Home));
        t.handle_key(&mut s, key(KeyCode::Char('q')));
        assert_eq!(t.cursor(), 1);
        assert!(screen(&mut t, &s).contains("[1] Eins"));
        t.handle_key(&mut s, key(KeyCode::Up));
        t.handle_key(&mut s, key(KeyCode::Char('q')));
        assert!(
            !screen(&mut t, &s).contains("[1] Eins"),
            "zweimal q nimmt heraus"
        );

        // Suche springt zum Treffer, F3 zum nächsten
        t.handle_key(&mut s, key(KeyCode::Home));
        t.handle_key(&mut s, key(KeyCode::Char('/')));
        for c in "zwei".chars() {
            t.handle_key(&mut s, key(KeyCode::Char(c)));
        }
        assert_eq!(t.cursor(), 1);
        t.handle_key(&mut s, key(KeyCode::F(3)));
        assert_eq!(t.cursor(), 3);
        assert!(screen(&mut t, &s).contains("Suche: zwei"));
        t.handle_key(&mut s, key(KeyCode::Enter));

        // Löschen und Sperre
        t.handle_key(&mut s, key(KeyCode::Char('l')));
        t.handle_key(&mut s, key(KeyCode::Delete));
        assert!(screen(&mut t, &s).contains("gesperrt"));
        assert_eq!(s.playlists.all()[0].len(), 4);
        t.handle_key(&mut s, key(KeyCode::Char('l')));
        t.handle_key(&mut s, key(KeyCode::Delete));
        assert_eq!(s.playlists.all()[0].len(), 3);
        assert_eq!(t.cursor(), 2, "Cursor bleibt in der Liste");

        // Registerkarten und Modi
        t.handle_key(&mut s, key(KeyCode::Tab));
        assert!(screen(&mut t, &s).contains("0 Einträge"));
        t.handle_key(&mut s, key(KeyCode::Char('r')));
        t.handle_key(&mut s, key(KeyCode::Char('z')));
        let sc = screen(&mut t, &s);
        assert!(
            sc.contains("Wiederholen: Playlist") && sc.contains("Zufall: an"),
            "{sc}"
        );
        t.handle_key(
            &mut s,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL),
        );
        assert!(t.quit);
    }
}
