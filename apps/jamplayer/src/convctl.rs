//! Konverter im Hauptfenster (X4, JamPlayer-Festlegung; Rückfragen 252 ff.).
//!
//! „Konvertieren …“ im Kontextmenü der Playlist und der Musikbibliothek öffnet den Dialog
//! ([`crate::convwin`]) für die gewählten Titel. „Konvertieren“ speichert die Einstellungen und
//! startet einen [`jam_convert::Batch`]; der Takt holt dessen Stand in den Dialog. Nach dem
//! Ende nimmt „In Playlist aufnehmen“ die erzeugten Dateien in die gezeigte Playlist auf.
//! Schließen während des Laufs bricht ihn ab.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use jam_convert::job::{self, Options};
use jam_convert::template::Values;
use jam_convert::{Batch, Encoders};
use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;

use super::FormWindow;
use crate::convwin::{
    external_of, folder_of, format_of, Action, ConvModel, ConvPane, RunView, CONV_KEY, CONV_OFFSET,
    CONV_SIZE,
};
use crate::i18n::tr;

/// Zustand des Konverters.
#[derive(Default)]
pub struct ConvState {
    pub pane: Option<ConvPane>,
    pub batch: Option<Batch>,
    chooser: Option<Receiver<Choice>>,
    /// Encoder (Tests: fest vorgegeben; sonst bei jedem Öffnen gesucht)
    pub encoders: Option<Encoders>,
}

impl FormWindow {
    /// Dialog für `paths` öffnen (nur vorhandene Dateien); `true`, wenn er (neu) offen ist.
    /// Während eines Laufs bleibt der laufende Dialog.
    pub fn conv_open(&mut self, paths: Vec<PathBuf>) -> bool {
        if self.conv.batch.as_ref().is_some_and(|b| !b.finished()) {
            return false;
        }
        let sources: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_file()).collect();
        let Some(first) = sources.first() else {
            return false;
        };
        let (tags, _) = job::source_tags(first);
        let model = ConvModel {
            cfg: self.settings.convert.clone(),
            encoders: self.conv.encoders.clone().unwrap_or_else(Encoders::detect),
            cpus: job::default_jobs() as u32,
            sample: Values::from_tags(&tags, first),
            sources,
        };
        self.conv.batch = None;
        let pos = self.conv.pane.as_ref().and_then(|p| p.pos);
        let mut pane = ConvPane::open(self.form.menu_look(), model);
        pane.pos = pos;
        self.conv.pane = Some(pane);
        true
    }

    /// Läuft ein Lauf oder eine Ordnerauswahl (Takt nötig)?
    pub(super) fn conv_active(&self) -> bool {
        self.conv.chooser.is_some() || self.conv.pane.as_ref().is_some_and(ConvPane::running)
    }

    /// Takt: Ordnerauswahl und Stand des Laufs; `true` bei Änderung.
    pub(super) fn conv_tick(&mut self) -> bool {
        let mut changed = self.conv_poll_chooser();
        if let (Some(b), Some(p)) = (self.conv.batch.as_ref(), self.conv.pane.as_mut()) {
            let v = RunView {
                files: b.files(),
                progress: b.progress(),
                finished: b.finished(),
            };
            changed |= p.set_run(v);
        }
        changed
    }

    fn conv_poll_chooser(&mut self) -> bool {
        let Some(rx) = &self.conv.chooser else {
            return false;
        };
        let c = match rx.try_recv() {
            Ok(c) => c,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(_) => {
                self.conv.chooser = None;
                return false;
            }
        };
        self.conv.chooser = None;
        match c {
            Choice::Chosen(p) if !p.is_empty() => {
                let Some(pane) = self.conv.pane.as_mut() else {
                    return false;
                };
                pane.model.cfg.folder = p[0].to_string_lossy().into_owned();
                pane.generation += 1;
                true
            }
            Choice::Unavailable(m) => {
                self.notice(tr("msg.no_chooser"), &m);
                true
            }
            _ => false,
        }
    }

    pub(super) fn conv_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let origin = self.main_pos.unwrap_or(env.origin);
        let Some(p) = self.conv.pane.as_ref() else {
            return Vec::new();
        };
        vec![ExtraSpec {
            key: CONV_KEY,
            title: format!("{} – JAM|Player", tr("conv.title")),
            size: CONV_SIZE,
            pos: Some(
                p.pos
                    .unwrap_or((origin.0 + CONV_OFFSET.0, origin.1 + CONV_OFFSET.1)),
            ),
            generation: p.generation,
            min_size: CONV_SIZE,
            max_size: (Some(CONV_SIZE.0), Some(CONV_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn conv_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.conv.pane.as_ref()?.render(size)
    }

    pub(super) fn conv_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.conv.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, CONV_SIZE);
        self.conv_action(a)
    }

    pub(super) fn conv_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.conv.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.conv_action(a)
    }

    pub(super) fn conv_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.conv.pane.as_mut() {
            p.pos = Some(pos);
        }
    }

    /// Fenster schließen; ein laufender Lauf wird abgebrochen (halbe Dateien entfernt).
    pub(super) fn conv_close(&mut self) -> Reaction {
        if let Some(b) = self.conv.batch.take() {
            b.cancel();
            // `Drop` wartet auf die Arbeits-Threads
        }
        Reaction {
            redraw: self.conv.pane.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Bedienung des Dialogs (auch für Tests).
    pub fn conv_action(&mut self, a: Action) -> Reaction {
        let redraw = |b| Reaction {
            redraw: b,
            ..Reaction::default()
        };
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => redraw(true),
            Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            Action::Close => self.conv_close(),
            Action::Start => redraw(self.conv_start()),
            Action::ChooseFolder => {
                if self.conv.chooser.is_none() {
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(chooser::choose(ChooseKind::Folder, tr("chooser.convert")));
                    });
                    self.conv.chooser = Some(rx);
                }
                Reaction::default()
            }
            Action::CancelRun => {
                if let Some(b) = &self.conv.batch {
                    b.cancel();
                }
                redraw(true)
            }
            Action::AddToPlaylist => {
                let out = self
                    .conv
                    .batch
                    .as_ref()
                    .map(Batch::outputs)
                    .unwrap_or_default();
                let mut r = self.conv_close();
                if !out.is_empty() && self.add_paths(&out) > 0 {
                    self.update();
                    r.redraw = true;
                }
                r
            }
        }
    }

    /// Einstellungen speichern und den Lauf starten.
    fn conv_start(&mut self) -> bool {
        let Some(p) = self.conv.pane.as_mut() else {
            return false;
        };
        let m = &p.model;
        let mut cfg = m.cfg.clone();
        cfg.clamp();
        let opts = Options {
            format: format_of(&cfg).clamp(),
            folder: folder_of(&cfg, &m.sources),
            template: cfg.template.clone(),
            sample_rate: (cfg.sample_rate > 0).then_some(cfg.sample_rate),
            jobs: m.jobs() as usize,
            unknown: tr("conv.unknown").to_owned(),
            encoders: m.encoders.clone(),
            external: external_of(&cfg),
            bits: cfg.bits,
            dither: cfg.dither,
        };
        if super::debug_enabled() {
            eprintln!(
                "Konverter: {} Titel nach {} ({})",
                m.sources.len(),
                opts.folder.display(),
                opts.format.name()
            );
        }
        let batch = Batch::start(m.sources.clone(), opts);
        p.set_run(RunView {
            files: batch.files(),
            progress: 0.0,
            finished: false,
        });
        self.conv.batch = Some(batch);
        self.settings.convert = cfg;
        self.save_settings();
        true
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use jam_convert::{FileStatus, Format};
    use jam_render::window::WindowContent;
    use jam_session::settings::Settings;

    use super::super::tests_support::wav;
    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::convwin::{Row, Target};
    use crate::testskin;

    fn window(tag: &str) -> (FormWindow, PathBuf) {
        let dir = std::env::temp_dir().join(format!("jam-x4-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let (player, pipe) = jam_audio::Player::offline(jam_core::AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        let mut session = jam_session::Session::new(player, 1);
        session.playlists.create("Default");
        win.attach(session);
        win.set_settings(Settings::default(), Some(dir.join("settings.json")));
        win.conv.encoders = Some(Encoders::detect());
        (win, dir)
    }

    fn wait_done(win: &mut FormWindow) {
        for _ in 0..500 {
            win.tick();
            if win.conv.batch.as_ref().is_some_and(Batch::finished) {
                win.tick();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("Lauf endet nicht");
    }

    /// Zwei Titel nach WAV 24 bit in einen gewählten Ordner, Vorlage `%Title%`; Einstellungen
    /// gespeichert; „In Playlist aufnehmen“ hängt die Ergebnisse an.
    #[test]
    fn convert_two_titles_and_add_to_playlist() {
        let (mut win, dir) = window("two");
        let srcs: Vec<_> = (1..=2)
            .map(|n| {
                let p = dir.join(format!("{n}.wav"));
                wav(&p, 8000, 400, &format!("Lied {n}"));
                p
            })
            .collect();
        let mut with_missing = srcs.clone();
        with_missing.push(dir.join("fehlt.wav"));
        assert!(win.conv_open(with_missing));
        let p = win.conv.pane.as_mut().unwrap();
        assert_eq!(p.model.sources.len(), 2, "fehlende Datei weggelassen");
        p.model.cfg.folder = dir.join("aus").to_string_lossy().into_owned();
        p.model.cfg.format = "wav".into();
        p.activate(Target::Next(Row::Bits, 0));
        p.edit = crate::textedit::TextEdit::new("%Title%", false);
        p.model.cfg.template = "%Title%".into();
        assert_eq!(p.model.format(), Format::Wav { bits: 24 });
        let r = win.conv_action(Action::Start);
        assert!(r.redraw);
        assert!(win.conv_active());
        wait_done(&mut win);
        let p = win.conv.pane.as_ref().unwrap();
        let run = p.run.as_ref().unwrap();
        assert!(run.finished);
        assert_eq!(run.done(), 2, "{:?}", run.files);
        assert!(!win.conv_active());
        for n in 1..=2 {
            let out = dir.join(format!("aus/Lied {n}.wav"));
            let i = jam_tags::fileinfo::read(&out).unwrap();
            assert_eq!(i.bit_depth, Some(24));
            assert_eq!(i.tags.title, format!("Lied {n}"));
        }
        let saved = Settings::load(&dir.join("settings.json")).unwrap();
        assert_eq!(saved.convert.format, "wav");
        assert_eq!(saved.convert.wav_bits, 24);
        assert_eq!(saved.convert.template, "%Title%");
        // In die Playlist
        win.conv_action(Action::AddToPlaylist);
        assert!(win.conv.pane.is_none());
        let s = win.session().unwrap();
        let list = &s.playlists.all()[0];
        assert_eq!(list.len(), 2);
        // nächstes Öffnen: Einstellungen wie zuletzt
        assert!(win.conv_open(srcs));
        assert_eq!(
            win.conv.pane.as_ref().unwrap().model.cfg.template,
            "%Title%"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Schließen während des Laufs bricht ab und lässt keine halben Dateien liegen.
    #[test]
    fn closing_cancels_run() {
        let (mut win, dir) = window("cancel");
        let src = dir.join("lang.wav");
        wav(&src, 44100, 600, "Lang");
        assert!(win.conv_open(vec![src.clone(), src]));
        let p = win.conv.pane.as_mut().unwrap();
        p.model.cfg.folder = dir.join("aus").to_string_lossy().into_owned();
        p.model.cfg.format = "wav".into();
        win.conv_action(Action::Start);
        win.conv_action(Action::CancelRun);
        wait_done(&mut win);
        let run = win.conv.pane.as_ref().unwrap().run.clone().unwrap();
        assert!(run
            .files
            .iter()
            .all(|f| matches!(f.status, FileStatus::Cancelled | FileStatus::Done)));
        win.conv_action(Action::Close);
        assert!(win.conv.batch.is_none());
        let left = std::fs::read_dir(dir.join("aus"))
            .map(|d| d.flatten().count())
            .unwrap_or(0);
        assert!(left <= 2, "halbe Dateien?");
        assert!(!has_part(&dir.join("aus")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn has_part(d: &Path) -> bool {
        std::fs::read_dir(d).is_ok_and(|rd| {
            rd.flatten().any(|e| {
                let p = e.path();
                if p.is_dir() {
                    has_part(&p)
                } else {
                    p.extension().is_some_and(|x| x == "part")
                }
            })
        })
    }

    /// Kontextmenüs der Playlist und der Bibliothek bieten „Konvertieren …“.
    #[test]
    fn context_menus_offer_convert() {
        let (mut win, dir) = window("menu");
        let p = dir.join("1.wav");
        wav(&p, 8000, 400, "Eins");
        win.add_paths(std::slice::from_ref(&p));
        win.tick();
        let items = win.playlist_menu();
        let it = items.iter().find(|i| i.id == "convert").expect("Eintrag");
        assert_eq!(it.text, "Konvertieren …");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
