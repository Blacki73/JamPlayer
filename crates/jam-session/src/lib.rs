//! Wiedergabesitzung: verbindet Player, Playlists, Wiedergabereihenfolge und Lesezeichen.
//!
//! Die Engine bekommt immer genau einen Titel im Voraus (für lückenlose Übergänge); welcher das
//! ist, entscheidet der [`Navigator`] nach Modus und Warteschlange.
#![forbid(unsafe_code)]

pub mod collect;
pub mod credentials;
pub mod settings;
pub mod state;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_audio::Player;
use jam_core::{PlayerEvent, PlayerState, TrackInfo, TrackSource};
use jam_playlist::{
    Advance, Bookmark, Bookmarks, Entry, ItemRef, Location, Navigator, PlaylistId, PlaylistSet,
};

pub struct Session {
    player: Player,
    pub playlists: PlaylistSet,
    pub nav: Navigator,
    pub bookmarks: Bookmarks,
    tags: HashMap<u64, ItemRef>,
    next_tag: u64,
    /// In der Engine als nächster eingereihter Eintrag (mit Kennung).
    enqueued: Option<(ItemRef, u64)>,
    playing: Option<(ItemRef, TrackInfo)>,
    state: PlayerState,
    position: Duration,
    /// Position für [`Session::resume`] nach dem Wiederherstellen.
    resume_position: Duration,
    /// Beim Abspielen als fehlend erkannte Dateien (X3), bis [`Session::take_missing`].
    missing: Vec<std::path::PathBuf>,
}

/// Quelle für die Engine; `None` für nicht (noch nicht) abspielbare Orte (URLs, Phase 11).
pub fn source_of(entry: &Entry, tag: u64) -> Option<TrackSource> {
    match entry.location.as_ref()? {
        Location::File(p) => Some(TrackSource {
            path: p.clone(),
            start: entry.range.map(|r| r.start).unwrap_or_default(),
            end: entry.range.and_then(|r| r.end),
            tag,
        }),
        // Radio (Y1): die Engine öffnet http(s)-Adressen über ihren Stream-Öffner
        Location::Url(u) if jam_audio::is_stream_url(Path::new(u)) => Some(TrackSource {
            path: PathBuf::from(u),
            start: Duration::ZERO,
            end: None,
            tag,
        }),
        Location::Url(_) => None,
    }
}

impl Session {
    pub fn new(player: Player, seed: u64) -> Self {
        Self {
            player,
            playlists: PlaylistSet::new(),
            nav: Navigator::new(seed),
            bookmarks: Bookmarks::default(),
            tags: HashMap::new(),
            next_tag: 1,
            enqueued: None,
            playing: None,
            state: PlayerState::Stopped,
            position: Duration::ZERO,
            resume_position: Duration::ZERO,
            missing: Vec::new(),
        }
    }

    /// Seit dem letzten Aufruf beim Abspielen als fehlend erkannte Dateien (X3,
    /// `skin-list-controls.md` §3.9: die Oberfläche zeigt sie danach als nicht verfügbar).
    pub fn take_missing(&mut self) -> Vec<std::path::PathBuf> {
        std::mem::take(&mut self.missing)
    }

    /// Datei des Eintrags fehlt (nur lokale Dateien).
    fn file_missing(&self, item: ItemRef) -> Option<std::path::PathBuf> {
        match self.entry(item)?.location.as_ref()? {
            Location::File(p) if !p.exists() => Some(p.clone()),
            _ => None,
        }
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    pub fn state(&self) -> PlayerState {
        self.state
    }

    /// Hörbarer Eintrag und seine Titelinformationen.
    pub fn now_playing(&self) -> Option<&(ItemRef, TrackInfo)> {
        self.playing.as_ref()
    }

    /// Daten des laufenden Titels ändern, wenn er aus der Datei `path` stammt (geänderte Tags,
    /// Dateiinfo V2); `true`, wenn geändert. MPRIS meldet sie beim nächsten Abgleich.
    pub fn update_playing(
        &mut self,
        path: &std::path::Path,
        f: impl FnOnce(&mut TrackInfo),
    ) -> bool {
        match self.playing.as_mut() {
            Some((_, info)) if info.path == path => {
                f(info);
                true
            }
            _ => false,
        }
    }

    /// Playlist-Eintrag des hörbaren Titels.
    pub fn now_playing_entry(&self) -> Option<&Entry> {
        self.entry(self.now_playing()?.0)
    }

    pub fn position(&self) -> Duration {
        self.position
    }

    /// Radio-Eintrag, der gewählt ist, aber noch nicht hörbar (Verbindungsaufbau, Y2): der
    /// aktuelle Eintrag ist eine Netzadresse, die Wiedergabe läuft, hörbar ist (noch) etwas
    /// anderes bzw. nichts.
    pub fn connecting(&self) -> Option<ItemRef> {
        if self.state != PlayerState::Playing {
            return None;
        }
        let cur = self.nav.current()?;
        let url = matches!(self.entry(cur)?.location, Some(Location::Url(_)));
        (url && self.playing.as_ref().map(|(i, _)| *i) != Some(cur)).then_some(cur)
    }

    fn entry(&self, item: ItemRef) -> Option<&Entry> {
        self.playlists.get(item.playlist)?.get(item.entry)
    }

    fn tagged_source(&mut self, item: ItemRef) -> Option<TrackSource> {
        let tag = self.next_tag;
        let src = source_of(self.entry(item)?, tag)?;
        self.next_tag += 1;
        self.tags.insert(tag, item);
        Some(src)
    }

    /// Eintrag direkt abspielen.
    pub fn play_item(&mut self, item: ItemRef) -> bool {
        self.nav.select(item, &self.playlists);
        self.start_current()
    }

    fn start_current(&mut self) -> bool {
        // eine wiederhergestellte Position gilt nur bis zum nächsten Start
        self.resume_position = Duration::ZERO;
        let Some(mut item) = self.nav.current() else {
            return false;
        };
        // fehlende Dateien überspringen (X3); höchstens einmal rund um die Playlist
        let limit = self.playlists.get(item.playlist).map_or(0, |l| l.len()) + 1;
        for _ in 0..limit {
            let Some(path) = self.file_missing(item) else {
                break;
            };
            self.missing.push(path);
            match self.nav.advance(Advance::Skip, &self.playlists) {
                Some(next) if next != item => item = next,
                _ => {
                    self.stop();
                    return false;
                }
            }
        }
        if self.file_missing(item).is_some() {
            self.stop();
            return false;
        }
        let Some(src) = self.tagged_source(item) else {
            return false;
        };
        self.tags.retain(|t, _| *t >= src.tag);
        self.enqueued = None;
        self.player.load([src]);
        self.refresh();
        true
    }

    /// Abspielen: Pause fortsetzen, sonst aktuellen bzw. ersten Eintrag starten.
    pub fn play(&mut self) -> bool {
        match self.state {
            PlayerState::Paused => {
                self.player.play();
                true
            }
            PlayerState::Playing => true,
            PlayerState::Stopped => {
                if self.nav.current().is_some() {
                    self.start_current()
                } else {
                    self.next_track()
                }
            }
        }
    }

    pub fn pause(&mut self) {
        self.player.pause();
    }

    pub fn toggle_pause(&mut self) {
        match self.state {
            PlayerState::Playing => self.pause(),
            _ => {
                self.play();
            }
        }
    }

    pub fn stop(&mut self) {
        self.player.stop();
        self.nav.finished();
        self.enqueued = None;
        self.player.set_queue(Vec::<TrackSource>::new());
    }

    /// Playlist `id` vergessen (vor dem Löschen, BUG-023): Navigation, eingereihter Titel und
    /// die Zuordnung der Kennungen. Noch anstehende Meldungen der Engine zu Titeln daraus
    /// (`TrackOpened`, `TrackStarted`) laufen danach ins Leere, statt die Navigation auf die
    /// gelöschte Playlist zurückzusetzen.
    pub fn forget_playlist(&mut self, id: PlaylistId) {
        self.nav.forget_playlist(id);
        self.tags.retain(|_, item| item.playlist != id);
        if self.enqueued.is_some_and(|(item, _)| item.playlist == id) {
            self.enqueued = None;
            self.player.set_queue(Vec::<TrackSource>::new());
        }
        if self
            .playing
            .as_ref()
            .is_some_and(|(item, _)| item.playlist == id)
        {
            self.playing = None;
        }
    }

    /// „Weiter“; am Ende der Liste wird angehalten.
    pub fn next_track(&mut self) -> bool {
        self.sync_to_audible();
        match self.nav.advance(Advance::Skip, &self.playlists) {
            Some(_) => self.start_current(),
            None => {
                self.stop();
                false
            }
        }
    }

    pub fn previous_track(&mut self) -> bool {
        self.sync_to_audible();
        match self.nav.previous(&self.playlists) {
            Some(_) => self.start_current(),
            None => false,
        }
    }

    pub fn seek(&mut self, position: Duration) {
        self.player.seek(position);
    }

    /// BUG-092: Wiederholen/Zufall setzen; gilt sofort, auch für den schon vorab eingereihten
    /// nächsten Titel (Ende des laufenden Titels). Ein Titel, den die Engine für den lückenlosen
    /// Übergang schon geöffnet hat (letzte Pufferlänge), bleibt wie bei [`Session::refresh`].
    pub fn set_mode(&mut self, mode: jam_playlist::PlayMode) {
        self.nav.set_mode(mode);
        self.refresh();
    }

    /// Der vorab eingereihte nächste Eintrag (lückenloser Übergang).
    pub fn enqueued(&self) -> Option<ItemRef> {
        self.enqueued.map(|(i, _)| i)
    }

    /// Nach Änderungen an Playlists, Modus oder Warteschlange: den vorab eingereihten Titel neu
    /// bestimmen. (Hat die Engine ihn für den lückenlosen Übergang schon geöffnet, bleibt er.)
    pub fn refresh(&mut self) {
        self.nav.invalidate();
        if self.nav.current().is_none() {
            return;
        }
        let want = self.nav.peek(Advance::Auto, &self.playlists);
        if want == self.enqueued.map(|(i, _)| i) && want.is_some() {
            return;
        }
        let src = want.and_then(|w| self.tagged_source(w));
        self.enqueued = match (&src, want) {
            (Some(s), Some(w)) => Some((w, s.tag)),
            _ => None,
        };
        self.player.set_queue(src);
    }

    /// Lesezeichen an der aktuellen Position.
    pub fn add_bookmark(&mut self, name: Option<String>) -> bool {
        self.add_bookmark_as(name, None)
    }

    /// Lesezeichen an der aktuellen Position mit Name und Art (`None`: aus dem Ort – Adresse
    /// = Radio, sonst Datei). Ohne Namen: bei Adressen der Titel des Eintrags (Sendername,
    /// BUG-100), sonst der Anzeigename des Titels.
    pub fn add_bookmark_as(
        &mut self,
        name: Option<String>,
        kind: Option<jam_playlist::BookmarkKind>,
    ) -> bool {
        let Some((item, info)) = &self.playing else {
            return false;
        };
        let Some(entry) = self.entry(*item) else {
            return false;
        };
        let Some(location) = entry.location.clone() else {
            return false;
        };
        let name = name.unwrap_or_else(|| match (&location, &entry.title) {
            (Location::Url(_), Some(t)) if !t.trim().is_empty() => t.clone(),
            _ => info.display_name(),
        });
        let kind = kind.unwrap_or_else(|| jam_playlist::BookmarkKind::from_key(None, &location));
        let b = Bookmark {
            name,
            location,
            range: entry.range,
            position: self.position,
            kind,
        };
        self.bookmarks.add(b);
        true
    }

    /// Verarbeitet alle anstehenden Ereignisse des Players und gibt sie für die Oberfläche
    /// weiter. Der Zustand der Sitzung entspricht danach dem letzten Ereignis; wer ihn je
    /// Ereignis braucht (z. B. den Eintrag zu `TrackStarted`), nimmt [`Session::poll_one`].
    pub fn poll(&mut self) -> Vec<PlayerEvent> {
        std::iter::from_fn(|| self.poll_one()).collect()
    }

    /// Ein Ereignis verarbeiten und weitergeben; `None`, wenn keins ansteht.
    pub fn poll_one(&mut self) -> Option<PlayerEvent> {
        loop {
            let ev = self.player.events().try_recv().ok()?;
            if self.handle(&ev) {
                return Some(ev);
            }
        }
    }

    /// Die Navigation folgt dem Decoder (`TrackOpened`), die Anzeige dem hörbaren Titel
    /// (`TrackStarted`). Der Decoder ist bis zu einer Pufferlänge voraus.
    /// Liefert `false` für Ereignisse, die nicht an die Oberfläche gehen.
    fn handle(&mut self, ev: &PlayerEvent) -> bool {
        match ev {
            PlayerEvent::TrackOpened { tag, .. } => {
                self.committed(*tag);
                return false;
            }
            PlayerEvent::TrackStarted(info) => {
                self.position = Duration::ZERO;
                let Some(item) = self.tags.get(&info.tag).copied() else {
                    return true;
                };
                self.tags.retain(|t, _| *t >= info.tag);
                self.fill_metadata(item, info);
                self.playing = Some((item, info.clone()));
            }
            // Auch ein fehlerhafter Titel ist „verbraucht“: danach weiterplanen. Fehlt die
            // Datei, erfährt es die Oberfläche (X3).
            PlayerEvent::TrackError { tag, path, .. } => {
                if !path.exists() && !jam_audio::is_stream_url(path) {
                    self.missing.push(path.clone());
                }
                self.committed(*tag)
            }
            PlayerEvent::Position { position, .. } => self.position = *position,
            PlayerEvent::StateChanged(s) => self.state = *s,
            PlayerEvent::QueueFinished => {
                if let Some((item, _)) = self.enqueued.take() {
                    // Die Engine war fertig, bevor der nachgereichte Titel ankam (z. B. sehr
                    // kurzer Titel vor einem fehlerhaften): ohne Ende-Meldung fortsetzen.
                    self.nav.select(item, &self.playlists);
                    if self.start_current() {
                        return false;
                    }
                }
                self.nav.finished();
                self.playing = None;
            }
        }
        true
    }

    /// Die Engine hat den Titel mit Kennung `tag` übernommen (geöffnet oder als fehlerhaft
    /// übersprungen).
    fn committed(&mut self, tag: u64) {
        let Some(item) = self.tags.get(&tag).copied() else {
            return;
        };
        if self.enqueued.map(|(_, t)| t) == Some(tag) {
            self.enqueued = None;
            if self.nav.advance(Advance::Auto, &self.playlists) != Some(item) {
                self.nav.resync(item, &self.playlists);
            }
        } else if self.nav.current() != Some(item) {
            // vorab geöffneter Titel, obwohl inzwischen anders geplant war
            self.nav.resync(item, &self.playlists);
        } else if self.enqueued.is_some() {
            return;
        }
        self.refresh();
    }

    /// Navigation auf den hörbaren Titel zurücksetzen (vor Benutzeraktionen; der Decoder kann
    /// schon einen Titel weiter sein).
    fn sync_to_audible(&mut self) {
        if let Some((item, _)) = self.playing {
            if self.nav.current() != Some(item) {
                self.nav.resync(item, &self.playlists);
            }
        }
    }

    /// Fehlende Metadaten eines Eintrags aus dem geöffneten Titel übernehmen.
    fn fill_metadata(&mut self, item: ItemRef, info: &TrackInfo) {
        if let Ok(list) = self.playlists.get_mut(item.playlist) {
            list.update(item.entry, |e| {
                if e.title.is_none() {
                    e.title = info.title.clone();
                }
                if e.artist.is_none() {
                    e.artist = info.artist.clone();
                }
                if e.album.is_none() {
                    e.album = info.album.clone();
                }
                if e.duration.is_none() {
                    e.duration = info.duration;
                }
            });
        }
    }
}

#[cfg(test)]
mod radio_tests {
    use super::*;

    /// Y1: Radio-Einträge (http/https) werden zur Quelle mit der Adresse als Pfad; andere
    /// Schemata bleiben unspielbar.
    #[test]
    fn url_entries_become_stream_sources() {
        let e = Entry::url("http://127.0.0.1:8000/live");
        let s = source_of(&e, 4).unwrap();
        assert_eq!(s.path, PathBuf::from("http://127.0.0.1:8000/live"));
        assert_eq!((s.start, s.end, s.tag), (Duration::ZERO, None, 4));
        assert!(source_of(&Entry::url("HTTPS://x/y.pls"), 1).is_some());
        assert!(source_of(&Entry::url("ftp://x/y"), 1).is_none());
    }
}
