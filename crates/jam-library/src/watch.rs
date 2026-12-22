//! Musikordner überwachen (W1): inotify über `rustix` (sichere Schnittstelle, kein eigenes
//! `unsafe`). Jeder Ordner bekommt eine eigene Beobachtung, neue Ordner kommen sofort dazu.
//! Ereignisse werden gesammelt und erst gemeldet, wenn [`Watcher::start`]s `debounce` lang
//! nichts mehr kam (höchstens nach dem Zehnfachen); ein übergelaufener Puffer meldet
//! [`Change::Rescan`].

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsStr;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
use rustix::io::Errno;

/// Gemeldete Änderung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Geänderte, neue oder verschwundene Pfade (Dateien oder Ordner)
    Paths(BTreeSet<PathBuf>),
    /// Ereignisse gingen verloren: alles neu prüfen
    Rescan,
}

/// Abstand, in dem der Hintergrundthread nach Ereignissen und dem Ende fragt.
const POLL: Duration = Duration::from_millis(50);

/// Laufende Überwachung; endet mit `drop`.
pub struct Watcher {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct State {
    fd: OwnedFd,
    wds: HashMap<i32, PathBuf>,
    /// Hinweis auf erschöpfte Beobachtungen schon gegeben
    warned: bool,
}

impl State {
    fn add(&mut self, dir: &Path) {
        let flags = WatchFlags::CREATE
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::DELETE
            | WatchFlags::MOVED_FROM
            | WatchFlags::MOVED_TO
            | WatchFlags::ATTRIB
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF
            | WatchFlags::ONLYDIR
            | WatchFlags::DONT_FOLLOW;
        match inotify::add_watch(&self.fd, dir, flags) {
            Ok(wd) => {
                self.wds.insert(wd, dir.to_path_buf());
            }
            Err(Errno::NOSPC) if !self.warned => {
                self.warned = true;
                eprintln!(
                    "Bibliothek: zu viele Ordner für die Überwachung \
                     (fs.inotify.max_user_watches); Änderungen erst beim nächsten Einlesen"
                );
            }
            Err(_) => {}
        }
    }

    /// `dir` und alle Unterordner beobachten (verknüpfte Ordner nicht).
    fn add_tree(&mut self, dir: &Path) {
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            self.add(&d);
            if let Ok(rd) = std::fs::read_dir(&d) {
                for e in rd.flatten() {
                    if e.file_type().is_ok_and(|t| t.is_dir()) {
                        todo.push(e.path());
                    }
                }
            }
        }
    }
}

impl Watcher {
    /// Beobachtet `roots` rekursiv und ruft `on_change` im Hintergrundthread.
    pub fn start(
        roots: Vec<PathBuf>,
        debounce: Duration,
        mut on_change: impl FnMut(Change) + Send + 'static,
    ) -> std::io::Result<Watcher> {
        let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        let mut st = State {
            fd,
            wds: HashMap::new(),
            warned: false,
        };
        for r in &roots {
            st.add_tree(r);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let thread = std::thread::Builder::new()
            .name("jam-library-watch".into())
            .spawn(move || {
                let mut pending: BTreeSet<PathBuf> = BTreeSet::new();
                let mut rescan = false;
                let mut first: Option<Instant> = None;
                let mut last = Instant::now();
                let mut buf = vec![std::mem::MaybeUninit::<u8>::uninit(); 16 * 1024];
                while !stop2.load(Ordering::Relaxed) {
                    let mut got = false;
                    let mut new_dirs = Vec::new();
                    {
                        let mut reader = inotify::Reader::new(&st.fd, &mut buf);
                        while let Ok(ev) = reader.next() {
                            got = true;
                            let flags = ev.events();
                            if flags.contains(ReadFlags::QUEUE_OVERFLOW) {
                                rescan = true;
                                continue;
                            }
                            if flags.contains(ReadFlags::IGNORED) {
                                st.wds.remove(&ev.wd());
                                continue;
                            }
                            let Some(dir) = st.wds.get(&ev.wd()) else {
                                continue;
                            };
                            let path = match ev.file_name() {
                                Some(n) => dir.join(OsStr::from_bytes(n.to_bytes())),
                                None => dir.clone(),
                            };
                            if flags.contains(ReadFlags::ISDIR)
                                && flags.intersects(ReadFlags::CREATE | ReadFlags::MOVED_TO)
                            {
                                new_dirs.push(path.clone());
                            }
                            // eigene Lösch-/Verschiebe-Meldung eines Ordners: nur für die
                            // Wurzeln nötig, sonst meldet der übergeordnete Ordner
                            if flags.intersects(ReadFlags::DELETE_SELF | ReadFlags::MOVE_SELF)
                                && !roots.contains(&path)
                            {
                                continue;
                            }
                            pending.insert(path);
                            if reader.is_buffer_empty() {
                                break;
                            }
                        }
                    }
                    for d in new_dirs {
                        st.add_tree(&d);
                    }
                    let now = Instant::now();
                    if got {
                        last = now;
                        first.get_or_insert(now);
                    }
                    if let Some(f) = first {
                        if now.duration_since(last) >= debounce
                            || now.duration_since(f) >= debounce * 10
                        {
                            first = None;
                            if std::mem::take(&mut rescan) {
                                pending.clear();
                                on_change(Change::Rescan);
                            } else if !pending.is_empty() {
                                on_change(Change::Paths(std::mem::take(&mut pending)));
                            }
                        }
                    }
                    if !got {
                        std::thread::sleep(POLL);
                    }
                }
            })?;
        Ok(Watcher {
            stop,
            thread: Some(thread),
        })
    }
}
