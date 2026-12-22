//! Viele Dateien mit N gleichzeitigen Aufträgen.
//!
//! [`Batch::start`] startet N Arbeits-Threads, die die Quellen der Reihe nach abholen. Der
//! Zustand jeder Datei (wartet, läuft mit Anteil, fertig mit Ziel, Fehler, abgebrochen) lässt
//! sich jederzeit abfragen. Freie Zielnamen werden unter einer Sperre vergeben, damit zwei
//! Aufträge nie denselben Namen wählen. Abbrechen beendet laufende Encoder und entfernt deren
//! halbe Dateien; Wartende werden „abgebrochen“.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use crate::job::{self, JobError, Options};

/// Zustand einer Datei.
#[derive(Debug, Clone, PartialEq)]
pub enum FileStatus {
    Waiting,
    Running,
    Done,
    Failed(String),
    Cancelled,
}

/// Eine Datei des Laufs.
#[derive(Debug, Clone, PartialEq)]
pub struct FileState {
    pub source: PathBuf,
    /// Ziel (vergeben, solange die Datei läuft; danach nur, wenn sie fertig ist)
    pub output: Option<PathBuf>,
    pub status: FileStatus,
    /// Anteil 0…1
    pub progress: f32,
}

impl FileState {
    /// Fertig, gescheitert oder abgebrochen.
    pub fn ended(&self) -> bool {
        !matches!(self.status, FileStatus::Waiting | FileStatus::Running)
    }
}

struct Shared {
    opts: Options,
    cancel: AtomicBool,
    next: AtomicUsize,
    files: Mutex<Vec<FileState>>,
    reserved: Mutex<HashSet<PathBuf>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ein laufender oder beendeter Konvertierlauf.
pub struct Batch {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl Batch {
    /// Lauf über `sources` starten.
    pub fn start(sources: Vec<PathBuf>, opts: Options) -> Batch {
        let n = opts.jobs.clamp(1, sources.len().max(1));
        let files = sources
            .into_iter()
            .map(|source| FileState {
                source,
                output: None,
                status: FileStatus::Waiting,
                progress: 0.0,
            })
            .collect();
        let shared = Arc::new(Shared {
            opts,
            cancel: AtomicBool::new(false),
            next: AtomicUsize::new(0),
            files: Mutex::new(files),
            reserved: Mutex::new(HashSet::new()),
        });
        let workers = (0..n)
            .map(|_| {
                let s = shared.clone();
                std::thread::spawn(move || work(&s))
            })
            .collect();
        Batch { shared, workers }
    }

    /// Zustand aller Dateien.
    pub fn files(&self) -> Vec<FileState> {
        lock(&self.shared.files).clone()
    }

    /// Gesamtfortschritt 0…1 (beendete Dateien zählen voll).
    pub fn progress(&self) -> f32 {
        let f = lock(&self.shared.files);
        if f.is_empty() {
            return 1.0;
        }
        let sum: f32 = f
            .iter()
            .map(|s| if s.ended() { 1.0 } else { s.progress })
            .sum();
        sum / f.len() as f32
    }

    /// Alle Dateien beendet.
    pub fn finished(&self) -> bool {
        lock(&self.shared.files).iter().all(FileState::ended)
    }

    /// Abbrechen (laufende Encoder werden beendet).
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.shared.cancel.load(Ordering::Relaxed)
    }

    /// Erzeugte Dateien in der Reihenfolge der Quellen.
    pub fn outputs(&self) -> Vec<PathBuf> {
        lock(&self.shared.files)
            .iter()
            .filter(|f| f.status == FileStatus::Done)
            .filter_map(|f| f.output.clone())
            .collect()
    }

    /// Fehler (Quelle, Meldung).
    pub fn errors(&self) -> Vec<(PathBuf, String)> {
        lock(&self.shared.files)
            .iter()
            .filter_map(|f| match &f.status {
                FileStatus::Failed(m) => Some((f.source.clone(), m.clone())),
                _ => None,
            })
            .collect()
    }

    /// Auf das Ende warten.
    pub fn wait(mut self) -> Vec<FileState> {
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
        self.files()
    }
}

impl Drop for Batch {
    /// Verworfen, solange er läuft: abbrechen und auf die Threads warten (keine halben Dateien,
    /// keine verwaisten Encoder).
    fn drop(&mut self) {
        if self.workers.is_empty() {
            return;
        }
        self.cancel();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

fn set(s: &Shared, k: usize, f: impl FnOnce(&mut FileState)) {
    if let Some(st) = lock(&s.files).get_mut(k) {
        f(st);
    }
}

/// Freien Zielnamen zu `base` vergeben und vormerken.
fn reserve(s: &Shared, base: &Path) -> PathBuf {
    let mut r = lock(&s.reserved);
    let ext = s.opts.format.extension();
    let p = crate::template::unique(base, ext, &|p: &Path| {
        r.contains(p) || p.exists() || job::part_path(p).exists()
    });
    r.insert(p.clone());
    p
}

fn work(s: &Shared) {
    loop {
        let k = s.next.fetch_add(1, Ordering::Relaxed);
        let Some(src) = lock(&s.files).get(k).map(|f| f.source.clone()) else {
            return;
        };
        if s.cancel.load(Ordering::Relaxed) {
            set(s, k, |f| f.status = FileStatus::Cancelled);
            continue;
        }
        set(s, k, |f| f.status = FileStatus::Running);
        let (tags, cover) = job::source_tags(&src);
        let out = reserve(s, &job::target_base(&src, &tags, &s.opts));
        set(s, k, |f| f.output = Some(out.clone()));
        let mut report = |p: f32| set(s, k, |f| f.progress = p);
        let r = job::convert(
            &src,
            &out,
            &s.opts,
            &tags,
            cover.as_ref(),
            &mut report,
            &s.cancel,
        );
        let status = match r {
            Ok(()) => FileStatus::Done,
            Err(e) => {
                lock(&s.reserved).remove(&out);
                match e {
                    JobError::Cancelled => FileStatus::Cancelled,
                    JobError::Failed(m) => FileStatus::Failed(m),
                }
            }
        };
        set(s, k, |f| {
            if status == FileStatus::Done {
                f.progress = 1.0;
            } else {
                // nichts geschrieben
                f.output = None;
            }
            f.status = status;
        });
    }
}
