//! S4 (W8): Fußzeile mit Funktionstasten und einfache Dialoge der Terminal-Oberfläche.
//!
//! Belegung (JamPlayer-Festlegung, Rückfrage 504): F1 Hilfe, F2 Playlist-Menü (Neu, Laden …,
//! Speichern unter …, Umbenennen, Schließen), F3 Suche, F4 Hinzufügen (Datei, Ordner oder
//! Adresse über eine Eingabezeile mit Tab-Vervollständigung), F5 Sortieren, F7 neue Playlist,
//! F8 Eintrag entfernen, F10 Beenden. Auswahl-Dialoge: ↑/↓ bzw. Ziffer, Enter, Esc. Alles wirkt
//! auf dieselbe Sitzung wie die übrigen Tasten.

use std::path::{Path, PathBuf};

use jam_core::PlayerState;
use jam_playlist::{formats, Entry, PlaylistId, SortKey};
use jam_session::Session;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

use super::Tui;
use crate::i18n::{tr, trf};

/// Funktionstasten der Fußzeile (Taste, Beschriftung).
pub(super) fn keys() -> [(&'static str, &'static str); 8] {
    [
        ("F1", tr("tui.key.help")),
        ("F2", tr("tui.key.playlist")),
        ("F3", tr("tui.key.search")),
        ("F4", tr("tui.key.add")),
        ("F5", tr("tui.key.sort")),
        ("F7", tr("tui.key.new")),
        ("F8", tr("tui.key.remove")),
        ("F10", tr("tui.key.quit")),
    ]
}

/// Fußzeile für `width` Spalten: alle Tasten mit vollen Beschriftungen, wenn sie passen,
/// sonst gleich breite Felder mit gekürzten Beschriftungen (die Tasten bleiben immer
/// sichtbar, notfalls ohne Beschriftung).
pub(super) fn footer(width: u16) -> Line<'static> {
    let keys = keys();
    let w = usize::from(width);
    let full: usize = keys
        .iter()
        .map(|(k, l)| k.chars().count() + 1 + l.chars().count())
        .sum::<usize>()
        + 2 * (keys.len() - 1);
    let key_style = Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD);
    let mut spans = Vec::new();
    if full <= w {
        for (n, (k, l)) in keys.iter().enumerate() {
            if n > 0 {
                spans.push(Span::raw("  "));
            }
            spans.push(Span::styled(*k, key_style));
            spans.push(Span::raw(format!(" {l}")));
        }
        return Line::from(spans);
    }
    let cell = w / keys.len();
    for (k, l) in keys {
        let room = cell.saturating_sub(k.chars().count());
        let label: String = l.chars().take(room).collect();
        spans.push(Span::styled(k, key_style));
        spans.push(Span::raw(format!("{label:<room$}")));
    }
    Line::from(spans)
}

/// Eintrag eines Auswahl-Dialogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    New,
    Load,
    SaveAs,
    Rename,
    Close,
    Sort(SortKey),
    Reverse,
}

/// Wofür eine Eingabezeile steht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Input {
    NewPlaylist,
    Rename,
    Load,
    SaveAs,
    Add,
}

impl Input {
    fn label(self) -> &'static str {
        match self {
            Input::NewPlaylist => tr("tui.ask.new"),
            Input::Rename => tr("tui.ask.rename"),
            Input::Load => tr("tui.ask.load"),
            Input::SaveAs => tr("tui.ask.save"),
            Input::Add => tr("tui.ask.add"),
        }
    }

    /// Pfade mit Tab vervollständigen?
    fn paths(self) -> bool {
        matches!(self, Input::Load | Input::SaveAs | Input::Add)
    }
}

/// Offener Dialog.
#[derive(Debug, Clone)]
pub(super) enum Dialog {
    Help,
    Menu {
        title: &'static str,
        items: Vec<(Choice, &'static str)>,
        sel: usize,
    },
    Input {
        kind: Input,
        text: String,
    },
}

fn playlist_menu() -> Dialog {
    Dialog::Menu {
        title: tr("tui.key.playlist"),
        items: vec![
            (Choice::New, tr("tui.pl.new")),
            (Choice::Load, tr("tui.pl.load")),
            (Choice::SaveAs, tr("tui.pl.save")),
            (Choice::Rename, tr("tui.pl.rename")),
            (Choice::Close, tr("tui.pl.close")),
        ],
        sel: 0,
    }
}

fn sort_menu() -> Dialog {
    Dialog::Menu {
        title: tr("menu.sort"),
        items: vec![
            (Choice::Sort(SortKey::Title), tr("menu.sort.title")),
            (Choice::Sort(SortKey::Artist), tr("menu.sort.artist")),
            (Choice::Sort(SortKey::Album), tr("menu.sort.album")),
            (Choice::Sort(SortKey::FileName), tr("menu.sort.filename")),
            (Choice::Sort(SortKey::Duration), tr("menu.sort.duration")),
            (Choice::Sort(SortKey::Path), tr("menu.sort.folder")),
            (Choice::Reverse, tr("menu.sort.reverse")),
        ],
        sel: 0,
    }
}

/// `base`, sonst `base (2)`, `base (3)` … – frei unter `taken`.
fn unique_name(base: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|c| !taken.iter().any(|t| t == c))
        .unwrap_or_else(|| base.to_owned())
}

fn names(s: &Session) -> Vec<String> {
    s.playlists.all().iter().map(|p| p.name.clone()).collect()
}

/// `~/…` zum Persönlichen Ordner.
fn expand(text: &str) -> PathBuf {
    match text.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(rest))
            .unwrap_or_else(|| PathBuf::from(text)),
        None => PathBuf::from(text),
    }
}

/// Tab-Vervollständigung eines Pfads: eindeutiger Treffer ganz (Ordner mit `/`), sonst der
/// gemeinsame Anfang aller Treffer. Liefert den neuen Text und die Treffer (Namen).
pub(super) fn complete(text: &str) -> (String, Vec<String>) {
    let (dir_part, prefix) = match text.rfind('/') {
        Some(i) => (&text[..=i], &text[i + 1..]),
        None => ("", text),
    };
    let dir = if dir_part.is_empty() {
        PathBuf::from(".")
    } else {
        expand(dir_part)
    };
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return (text.to_owned(), Vec::new());
    };
    let mut hits: Vec<(String, bool)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            (name.starts_with(prefix) && (prefix.starts_with('.') || !name.starts_with('.')))
                .then(|| (name, e.path().is_dir()))
        })
        .collect();
    hits.sort_by(|a, b| jam_playlist::playlist::natural_cmp(&a.0, &b.0));
    let names: Vec<String> = hits.iter().map(|(n, _)| n.clone()).collect();
    match hits.as_slice() {
        [] => (text.to_owned(), names),
        [(n, d)] => (format!("{dir_part}{n}{}", if *d { "/" } else { "" }), names),
        _ => {
            let first: Vec<char> = hits[0].0.chars().collect();
            let common = hits[1..].iter().fold(first.len(), |len, (n, _)| {
                n.chars()
                    .zip(first.iter())
                    .take(len)
                    .take_while(|(a, b)| a == *b)
                    .count()
            });
            let common: String = first[..common].iter().collect();
            (format!("{dir_part}{common}"), names)
        }
    }
}

impl Tui {
    /// Funktionstaste oder Taste in einem offenen Dialog; `true`, wenn behandelt.
    pub(super) fn dialog_key(&mut self, s: &mut Session, key: KeyEvent) -> bool {
        if let Some(d) = self.dialog.take() {
            self.dialog = self.dialog_step(s, d, key);
            return true;
        }
        match key.code {
            KeyCode::F(1) => self.dialog = Some(Dialog::Help),
            KeyCode::F(2) => self.dialog = Some(playlist_menu()),
            KeyCode::F(4) => self.ask(Input::Add, String::new()),
            KeyCode::F(5) => self.dialog = Some(sort_menu()),
            KeyCode::F(7) => self.ask_new(s),
            KeyCode::F(8) => self.remove_entry(s),
            _ => return false,
        }
        true
    }

    fn ask(&mut self, kind: Input, text: String) {
        self.dialog = Some(Dialog::Input { kind, text });
    }

    fn ask_new(&mut self, s: &Session) {
        self.ask(
            Input::NewPlaylist,
            unique_name(tr("pl.new_name"), &names(s)),
        );
    }

    /// Ein Schritt im Dialog `d`; liefert den weiter offenen Dialog.
    fn dialog_step(&mut self, s: &mut Session, d: Dialog, key: KeyEvent) -> Option<Dialog> {
        match d {
            Dialog::Help => None,
            Dialog::Menu { title, items, sel } => {
                let pick = match key.code {
                    KeyCode::Esc | KeyCode::F(10) => return None,
                    KeyCode::Up => {
                        let sel = (sel + items.len() - 1) % items.len();
                        return Some(Dialog::Menu { title, items, sel });
                    }
                    KeyCode::Down => {
                        let sel = (sel + 1) % items.len();
                        return Some(Dialog::Menu { title, items, sel });
                    }
                    KeyCode::Enter => sel,
                    KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                        let k = c as usize - '1' as usize;
                        if k >= items.len() {
                            return Some(Dialog::Menu { title, items, sel });
                        }
                        k
                    }
                    _ => return Some(Dialog::Menu { title, items, sel }),
                };
                self.choose(s, items[pick].0);
                self.dialog.take()
            }
            Dialog::Input { kind, mut text } => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                match key.code {
                    KeyCode::Esc => return None,
                    KeyCode::Enter => {
                        self.submit(s, kind, text.trim());
                        return self.dialog.take();
                    }
                    KeyCode::Backspace => {
                        text.pop();
                    }
                    KeyCode::Tab if kind.paths() => {
                        let (t, hits) = complete(&text);
                        if hits.len() > 1 && t == text {
                            self.say(hits.join("  "));
                        }
                        text = t;
                    }
                    KeyCode::Char('u') if ctrl => text.clear(),
                    KeyCode::Char(c) if !ctrl => text.push(c),
                    _ => {}
                }
                Some(Dialog::Input { kind, text })
            }
        }
    }

    fn choose(&mut self, s: &mut Session, c: Choice) {
        let current = self.shown.and_then(|id| s.playlists.get(id));
        match c {
            Choice::New => self.ask_new(s),
            Choice::Load => self.ask(Input::Load, cwd_prefix()),
            Choice::SaveAs => {
                let name = current.map_or_else(String::new, |p| file_safe(&p.name));
                self.ask(Input::SaveAs, format!("{}{name}.m3u8", cwd_prefix()));
            }
            Choice::Rename => {
                if let Some(p) = current {
                    let name = p.name.clone();
                    self.ask(Input::Rename, name);
                }
            }
            Choice::Close => self.close_playlist(s),
            Choice::Sort(key) => self.edit_shown(s, |p| p.sort(key, false)),
            Choice::Reverse => self.edit_shown(s, |p| p.reverse()),
        }
    }

    fn edit_shown(
        &mut self,
        s: &mut Session,
        f: impl FnOnce(&mut jam_playlist::Playlist) -> Result<(), jam_playlist::Error>,
    ) {
        let Some(id) = self.shown else {
            return;
        };
        match s.playlists.get_mut(id).and_then(f) {
            Ok(()) => s.refresh(),
            Err(e) => self.say(e.to_string()),
        }
    }

    fn submit(&mut self, s: &mut Session, kind: Input, text: &str) {
        if text.is_empty() {
            return;
        }
        match kind {
            Input::NewPlaylist => {
                let id = s.playlists.create(unique_name(text, &names(s)));
                self.show(s, id);
            }
            Input::Rename => {
                if let Some(id) = self.shown {
                    if let Err(e) = s.playlists.rename(id, text) {
                        self.say(e.to_string());
                    }
                }
            }
            Input::Load => self.load(s, &expand(text)),
            Input::SaveAs => self.save(s, &expand(text)),
            Input::Add => self.add(s, text),
        }
    }

    fn show(&mut self, s: &mut Session, id: PlaylistId) {
        let _ = s.playlists.set_active(id);
        self.shown = Some(id);
        self.set_cursor(0, s);
    }

    fn load(&mut self, s: &mut Session, path: &Path) {
        match formats::read_list(path, jam_playlist::text::DEFAULT_FALLBACK) {
            Ok(l) => {
                let base = l.name.unwrap_or_else(|| {
                    path.file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| tr("pl.new_name").to_owned())
                });
                let id = s.playlists.create(unique_name(&base, &names(s)));
                let n = l.entries.len();
                if let Ok(p) = s.playlists.get_mut(id) {
                    let _ = p.add(l.entries);
                }
                self.show(s, id);
                self.say(trf("tui.loaded", &[("n", &n.to_string())]));
            }
            Err(e) => self.say(format!("{}: {e}", path.display())),
        }
    }

    fn save(&mut self, s: &mut Session, path: &Path) {
        let Some(p) = self.shown.and_then(|id| s.playlists.get(id)) else {
            return;
        };
        let path = if formats::Format::from_path(path).is_some() {
            path.to_path_buf()
        } else {
            path.with_extension("m3u8")
        };
        match formats::write(&path, p.entries()) {
            Ok(()) => self.say(trf("tui.saved", &[("file", &path.display().to_string())])),
            Err(e) => self.say(format!("{}: {e}", path.display())),
        }
    }

    /// Datei, Ordner (rekursiv) oder Adresse an die angezeigte Playlist anhängen.
    fn add(&mut self, s: &mut Session, text: &str) {
        let entries = if text.contains("://") {
            vec![Entry::url(text)]
        } else {
            let c = jam_session::collect::collect(
                &[expand(text)],
                jam_playlist::text::DEFAULT_FALLBACK,
            );
            if let Some((p, e)) = c.errors.first() {
                self.say(format!("{}: {e}", p.display()));
            }
            c.entries
        };
        if entries.is_empty() {
            return;
        }
        let id = match self.shown {
            Some(id) => id,
            None => {
                let id = s.playlists.create(tr("pl.new_name"));
                self.show(s, id);
                id
            }
        };
        match s.playlists.get_mut(id).and_then(|p| p.add(entries)) {
            Ok(ids) => {
                s.refresh();
                self.say(trf("tui.added", &[("n", &ids.len().to_string())]));
            }
            Err(e) => self.say(e.to_string()),
        }
    }

    /// Eintrag unter dem Cursor entfernen (F8, Entf).
    pub(super) fn remove_entry(&mut self, s: &mut Session) {
        let Some(item) = self.cursor_item(s) else {
            return;
        };
        match s
            .playlists
            .get_mut(item.playlist)
            .and_then(|p| p.remove(&[item.entry]))
        {
            Ok(_) => {
                s.nav.dequeue(item);
                s.refresh();
                self.set_cursor(self.cursor(), s);
            }
            Err(e) => self.say(e.to_string()),
        }
    }

    /// Angezeigte Playlist schließen (wie „Löschen“ der Skin-Oberfläche: die letzte wird
    /// geleert, die Wiedergabe aus ihr stoppt).
    fn close_playlist(&mut self, s: &mut Session) {
        let Some(id) = self.shown else {
            return;
        };
        let running = s.now_playing().map(|(i, _)| i.playlist).or_else(|| {
            (s.state() != PlayerState::Stopped)
                .then(|| s.nav.current())
                .flatten()
                .map(|i| i.playlist)
        });
        if running == Some(id) {
            s.stop();
        }
        s.forget_playlist(id);
        let all = s.playlists.all();
        let pos = all.iter().position(|p| p.id == id).unwrap_or(0);
        if all.len() <= 1 {
            if let Ok(l) = s.playlists.get_mut(id) {
                l.set_locked(false);
                let _ = l.clear();
            }
        } else {
            let _ = s.playlists.remove(id);
            let all = s.playlists.all();
            let next = all[pos.min(all.len() - 1)].id;
            self.show(s, next);
        }
        s.refresh();
        self.set_cursor(0, s);
    }

    /// Eingabezeile (statt der Fußzeile), falls offen.
    pub(super) fn input_line(&self) -> Option<Line<'static>> {
        let Some(Dialog::Input { kind, text }) = &self.dialog else {
            return None;
        };
        Some(Line::from(vec![
            Span::raw(format!("{}: ", kind.label())).bold(),
            Span::raw(text.clone()),
            Span::raw("▏"),
        ]))
    }

    /// Hilfe bzw. Auswahl-Dialog über der Liste.
    pub(super) fn draw_dialog(&self, f: &mut Frame, area: Rect) {
        match &self.dialog {
            Some(Dialog::Help) => {
                // Funktionstasten, darunter die übrigen Tasten; umbrochen, über dem ganzen
                // Terminal
                let area = f.area();
                let fkeys = keys()
                    .iter()
                    .map(|(k, l)| format!("{k} {l}"))
                    .collect::<Vec<_>>()
                    .join(" · ");
                let text = vec![
                    Line::from(fkeys).bold(),
                    Line::from(""),
                    Line::from(tr("tui.help")),
                ];
                let w = (area.width * 4 / 5).max(20);
                let inner = usize::from(w.saturating_sub(2)).max(1);
                let rows: usize = text
                    .iter()
                    .map(|l| l.width().div_ceil(inner).max(1) + 1)
                    .sum();
                let r = centered(area, w, rows as u16 + 2);
                f.render_widget(Clear, r);
                f.render_widget(
                    Paragraph::new(text)
                        .wrap(Wrap { trim: true })
                        .block(Block::bordered().title(format!(" {} ", tr("tui.key.help")))),
                    r,
                );
            }
            Some(Dialog::Menu { title, items, sel }) => {
                let list: Vec<ListItem> = items
                    .iter()
                    .enumerate()
                    .map(|(n, (_, l))| ListItem::new(format!("{} {l}", n + 1)))
                    .collect();
                let w = items
                    .iter()
                    .map(|(_, l)| l.chars().count() as u16 + 6)
                    .max()
                    .unwrap_or(10)
                    .max(title.chars().count() as u16 + 6);
                let r = centered(area, w, items.len() as u16 + 2);
                let mut st = ListState::default().with_selected(Some(*sel));
                f.render_widget(Clear, r);
                f.render_stateful_widget(
                    List::new(list)
                        .block(Block::bordered().title(format!(" {title} ")))
                        .highlight_style(Style::new().add_modifier(Modifier::REVERSED)),
                    r,
                    &mut st,
                );
            }
            _ => {}
        }
    }
}

/// Rechteck `w`×`h` mittig in `area` (höchstens so groß wie `area`).
fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let [_, mid, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(h.min(area.height)),
        Constraint::Fill(1),
    ])
    .areas(area);
    let [_, r, _] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(w.min(area.width)),
        Constraint::Fill(1),
    ])
    .areas(mid);
    r
}

/// Arbeitsordner mit `/` als Vorgabe der Pfad-Eingaben.
fn cwd_prefix() -> String {
    std::env::current_dir()
        .map(|d| format!("{}/", d.display()))
        .unwrap_or_default()
}

/// Playlist-Name als Dateiname (ohne `/` und Steuerzeichen).
fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| if c == '/' || c.is_control() { '_' } else { c })
        .collect()
}
