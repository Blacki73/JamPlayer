//! Stream-Aufnahme (Y3, JamPlayer-Festlegung): schneidet den laufenden Sender mit.
//!
//! - **Rohdaten, verlustfrei (Vorgabe):** geschrieben werden die Bytes, wie sie vom Netz kommen
//!   (ohne ICY-Metadaten): MP3 als `.mp3`, AAC-ADTS als `.aac`, Ogg als `.ogg`, bei HLS der
//!   ausgepackte Elementarstrom (ADTS bzw. MP3). Vor MP3/AAC steht ein ID3v2.4-Block mit Titel,
//!   Interpret, Sender (Album) und Adresse (Kommentar); Ogg/FLAC bekommen ihre Tags beim
//!   Abschluss über `jam-tags`.
//! - **Neu kodieren (wahlweise):** die Rohdatei wird nach dem Titel mit dem Konverter (X4) in
//!   das gewählte Format umgewandelt; danach wird sie gelöscht. Scheitert das, bleibt die
//!   Rohdatei unter ihrem eigenen Namen liegen.
//! - **Aufteilen:** eine Datei je Titel, genau an der Stelle des Titelwechsels im Strom (ICY:
//!   der Metadatenblock; HLS: Anfang des Segments). Ogg wird an der nächsten Seitengrenze
//!   geteilt, die neue Datei beginnt mit den Kopfseiten des Stroms. Name nach Vorlage (wie der
//!   Konverter, zusätzlich `%Station%`). Ohne Aufteilen eine Datei „Sender Datum Uhrzeit“.
//! - „Ersten, unvollständigen Titel verwerfen“: ist beim Start ein Titel bekannt, beginnt die
//!   Aufnahme erst mit dem nächsten Titelwechsel.
//! - Nichts wird überschrieben (sonst „ (2)“ usw.); geschrieben wird in `NAME.part` bzw.
//!   `NAME.part.ROH` (beim Neukodieren) und erst am Ende umbenannt.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use jam_convert::template::{self, Values};
use jam_convert::{Encoders, Format};
use jam_tags::fileinfo::TagFields;

use crate::icy::split_title;
use crate::ogg::Page;

/// Vorgabe-Vorlage der Dateinamen.
pub const DEFAULT_TEMPLATE: &str = "%Station%/%Artist% - %Title%";

/// Wie gespeichert wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecordFormat {
    /// Rohdaten ohne Neukodierung
    #[default]
    Raw,
    /// über den Konverter (X4) neu kodieren
    Convert(Format),
}

/// Einstellungen einer Aufnahme.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordOptions {
    /// Zielordner
    pub folder: PathBuf,
    /// Vorlage für Ordner und Namen (beim Aufteilen)
    pub template: String,
    /// eine Datei je Titel
    pub split: bool,
    /// ersten, unvollständigen Titel verwerfen
    pub discard_first: bool,
    pub format: RecordFormat,
    /// Name des Senders (z. B. aus der Playlist); sonst `icy-name`, sonst der Rechnername
    pub station: Option<String>,
    /// Text für fehlende Angaben in Namen
    pub unknown: String,
    /// Encoder für [`RecordFormat::Convert`]
    pub encoders: Encoders,
    /// externes Programm statt des eingebauten Encoders (F5)
    pub external: bool,
    /// nur den laufenden Titel aufnehmen und beim nächsten Titelwechsel selbst beenden
    /// (`acPlayerRadioCaptureSingleTrack`, Y6, Antwort 295 [UNBESTÄTIGT]); Name wie beim
    /// Aufteilen
    pub single: bool,
}

impl RecordOptions {
    pub fn new(folder: PathBuf) -> RecordOptions {
        RecordOptions {
            folder,
            template: DEFAULT_TEMPLATE.into(),
            split: true,
            discard_first: false,
            format: RecordFormat::Raw,
            station: None,
            unknown: "Unbekannt".into(),
            encoders: Encoders::default(),
            external: false,
            single: false,
        }
    }
}

/// Zustand einer Aufnahme (für Anzeige und Skin).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordStatus {
    /// läuft
    pub active: bool,
    /// Dauer der Aufnahme
    pub elapsed: Duration,
    /// geschriebene Bytes insgesamt
    pub bytes: u64,
    /// Zieldatei, in die gerade geschrieben wird (endgültiger Name)
    pub file: Option<PathBuf>,
    /// Größe der laufenden Datei
    pub file_bytes: u64,
    /// fertige Dateien
    pub finished: Vec<PathBuf>,
    /// Umwandlungen, die noch laufen
    pub converting: usize,
    /// Fehler (beendet die Aufnahme bzw. betrifft eine Umwandlung)
    pub error: Option<String>,
    /// nur ein Titel ([`RecordOptions::single`])
    pub single: bool,
}

/// Was im Hintergrund fertig wird (Umwandlungen).
#[derive(Debug, Default)]
struct Out {
    finished: Vec<PathBuf>,
    converting: usize,
    error: Option<String>,
    /// Namen, die eine laufende Umwandlung noch belegt
    reserved: HashSet<PathBuf>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Laufende Datei.
struct Current {
    /// endgültiger Name
    target: PathBuf,
    /// Zwischendatei
    part: PathBuf,
    file: BufWriter<File>,
    tags: TagFields,
    /// geschriebene Bytes (mit Tag) bzw. Nutzbytes
    bytes: u64,
    audio: u64,
}

/// Endung der Rohdaten, die Ogg-Seiten sind.
pub fn is_ogg(ext: &str) -> bool {
    matches!(ext, "ogg" | "oga" | "opus")
}

/// Endungen, vor die ein ID3v2-Block geschrieben wird.
fn takes_id3(ext: &str) -> bool {
    matches!(ext, "mp3" | "mp2" | "aac")
}

/// Mitschnitt eines Stroms (gehört zu einem offenen Sender).
pub(crate) struct Recorder {
    opts: RecordOptions,
    raw_ext: String,
    url: String,
    station: String,
    started: Instant,
    stopped: Option<Instant>,
    active: bool,
    total: u64,
    /// bekannter Titel an der Schreibposition
    title: Option<String>,
    /// wartet auf den ersten Titelwechsel
    waiting: bool,
    /// Ogg: beim nächsten Seitenanfang neue Datei
    split_pending: bool,
    cur: Option<Current>,
    out: Arc<Mutex<Out>>,
    /// Fehler, der die Aufnahme beendet hat
    error: Option<String>,
}

impl Recorder {
    /// Neue Aufnahme; `title` = Titel an der Stelle, an der sie beginnt.
    pub(crate) fn new(
        opts: RecordOptions,
        raw_ext: &str,
        url: &str,
        station: String,
        title: Option<String>,
    ) -> Recorder {
        let waiting = opts.discard_first && opts.split && !opts.single && title.is_some();
        Recorder {
            opts,
            raw_ext: raw_ext.to_owned(),
            url: url.to_owned(),
            station,
            started: Instant::now(),
            stopped: None,
            active: true,
            total: 0,
            title,
            waiting,
            split_pending: false,
            cur: None,
            out: Arc::default(),
            error: None,
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.active
    }

    pub(crate) fn ogg(&self) -> bool {
        is_ogg(&self.raw_ext)
    }

    /// Rohe Bytes (nicht Ogg).
    pub(crate) fn write(&mut self, data: &[u8]) {
        if !self.active || self.waiting || data.is_empty() {
            return;
        }
        if self.cur.is_none() && !self.open(&[]) {
            return;
        }
        self.put(data);
    }

    /// Eine Ogg-Seite; `header` = gehört zu den Kopfseiten, `headers` = alle Kopfseiten des
    /// laufenden Stroms.
    pub(crate) fn page(&mut self, p: &Page, header: bool, headers: &[u8]) {
        if !self.active || self.waiting {
            return;
        }
        if header {
            // neuer logischer Strom mitten in der Datei (verkettet) bzw. Kopf ohne Datei:
            // kommt beim Öffnen der nächsten Datei über `headers`
            if self.cur.is_some() && !self.split_pending {
                self.put(&p.0);
            }
            return;
        }
        if self.split_pending && self.opts.single {
            // nur ein Titel: an der ersten Seite des nächsten Titels Schluss
            self.split_pending = false;
            self.finish();
            return;
        }
        if self.cur.is_none() || self.split_pending {
            self.split_pending = false;
            self.close();
            if !self.open(headers) {
                return;
            }
        }
        self.put(&p.0);
    }

    /// Neuer Titel an der Schreibposition (alle Bytes davor sind geschrieben).
    pub(crate) fn title(&mut self, t: &str) {
        if self.title.as_deref() == Some(t) {
            return;
        }
        self.title = Some(t.to_owned());
        if !self.active {
            return;
        }
        if self.waiting {
            self.waiting = false;
            return;
        }
        if self.opts.single {
            // nur ein Titel (Y6): beim Wechsel beenden; Ogg an der nächsten Seite
            if self.ogg() && self.cur.is_some() {
                self.split_pending = true;
            } else {
                self.finish();
            }
            return;
        }
        if !self.opts.split {
            return;
        }
        if self.ogg() {
            self.split_pending = self.cur.is_some();
        } else {
            self.close();
        }
    }

    /// Aufnahme beenden: laufende Datei abschließen.
    pub(crate) fn finish(&mut self) {
        if !self.active {
            return;
        }
        self.close();
        self.active = false;
        self.stopped = Some(Instant::now());
    }

    pub(crate) fn status(&self) -> RecordStatus {
        let out = lock(&self.out);
        RecordStatus {
            active: self.active,
            elapsed: self.stopped.unwrap_or_else(Instant::now) - self.started,
            bytes: self.total,
            file: self.cur.as_ref().map(|c| c.target.clone()),
            file_bytes: self.cur.as_ref().map_or(0, |c| c.bytes),
            finished: out.finished.clone(),
            converting: out.converting,
            error: self.error.clone().or_else(|| out.error.clone()),
            single: self.opts.single,
        }
    }

    fn fail(&mut self, e: String) {
        eprintln!("Aufnahme: {e}");
        if let Some(c) = self.cur.take() {
            drop(c.file);
            let _ = std::fs::remove_file(&c.part);
        }
        self.error = Some(e);
        self.active = false;
        self.stopped = Some(Instant::now());
    }

    fn put(&mut self, data: &[u8]) {
        let Some(c) = self.cur.as_mut() else { return };
        if let Err(e) = c.file.write_all(data) {
            let msg = format!("{}: {e}", c.part.display());
            self.fail(msg);
            return;
        }
        c.bytes += data.len() as u64;
        c.audio += data.len() as u64;
        self.total += data.len() as u64;
    }

    /// Tags und Name der nächsten Datei.
    fn next_name(&self) -> (PathBuf, TagFields) {
        let (artist, title) = self
            .title
            .as_deref()
            .map(split_title)
            .unwrap_or((None, None));
        let mut tags = TagFields {
            artist: artist.unwrap_or_default(),
            title: title.unwrap_or_default(),
            album: self.station.clone(),
            comment: self.url.clone(),
            ..TagFields::default()
        };
        let rel = if self.opts.split || self.opts.single {
            let v = Values {
                artist: tags.artist.clone(),
                title: tags.title.clone(),
                station: self.station.clone(),
                file_name: self.station.clone(),
                ..Values::default()
            };
            template::render(&self.opts.template, &v, &self.opts.unknown)
        } else {
            let name = format!(
                "{} {}",
                self.station,
                chrono::Local::now().format("%Y-%m-%d %H-%M-%S")
            );
            tags.title = name.clone();
            tags.artist.clear();
            let v = Values {
                station: self.station.clone(),
                file_name: name,
                ..Values::default()
            };
            template::render("%Station%/%FileName%", &v, &self.opts.unknown)
        };
        if tags.title.is_empty() {
            tags.title = self.station.clone();
        }
        (self.opts.folder.join(rel), tags)
    }

    fn ext(&self) -> String {
        match self.opts.format {
            RecordFormat::Raw => self.raw_ext.clone(),
            RecordFormat::Convert(f) => f.extension().to_owned(),
        }
    }

    fn part_of(&self, target: &Path) -> PathBuf {
        let mut s = target.as_os_str().to_owned();
        s.push(".part");
        if let RecordFormat::Convert(_) = self.opts.format {
            s.push(".");
            s.push(&self.raw_ext);
        }
        PathBuf::from(s)
    }

    /// Ist der Name schon vergeben (Datei, Zwischendatei, laufende Umwandlung)?
    fn taken(&self, p: &Path) -> bool {
        p.exists() || self.part_of(p).exists() || lock(&self.out).reserved.contains(p)
    }

    /// Neue Datei anlegen; `prefix` (Ogg-Kopfseiten) kommt zuerst.
    fn open(&mut self, prefix: &[u8]) -> bool {
        let (base, tags) = self.next_name();
        let ext = self.ext();
        let target = template::unique(&base, &ext, &|p| self.taken(p));
        let part = self.part_of(&target);
        if let Some(dir) = part.parent() {
            if let Err(e) = std::fs::create_dir_all(dir) {
                self.fail(format!("{}: {e}", dir.display()));
                return false;
            }
        }
        let file = match File::create_new(&part) {
            Ok(f) => f,
            Err(e) => {
                self.fail(format!("{}: {e}", part.display()));
                return false;
            }
        };
        if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
            eprintln!("Aufnahme: {}", target.display());
        }
        self.cur = Some(Current {
            target,
            part,
            file: BufWriter::new(file),
            tags: tags.clone(),
            bytes: 0,
            audio: 0,
        });
        if takes_id3(&self.raw_ext) {
            let tag = crate::id3::encode(&crate::id3::Fields {
                title: tags.title,
                artist: tags.artist,
                album: tags.album,
                comment: tags.comment,
            });
            let Some(c) = self.cur.as_mut() else {
                return false;
            };
            if let Err(e) = c.file.write_all(&tag) {
                let msg = format!("{}: {e}", c.part.display());
                self.fail(msg);
                return false;
            }
            c.bytes += tag.len() as u64;
        }
        if !prefix.is_empty() {
            self.put(prefix);
        }
        self.cur.is_some()
    }

    /// Laufende Datei abschließen (umbenennen bzw. umwandeln lassen).
    fn close(&mut self) {
        let Some(mut c) = self.cur.take() else { return };
        let flushed = c.file.flush();
        drop(c.file);
        if let Err(e) = flushed {
            let _ = std::fs::remove_file(&c.part);
            self.error = Some(format!("{}: {e}", c.part.display()));
            return;
        }
        if c.audio == 0 {
            let _ = std::fs::remove_file(&c.part);
            return;
        }
        match self.opts.format {
            RecordFormat::Raw => {
                if !takes_id3(&self.raw_ext) {
                    // Ogg/FLAC: Vorbis-Kommentare über jam-tags (gelingt das nicht, bleibt die
                    // Datei ohne Tags)
                    if let Err(e) = jam_tags::fileinfo::write_new(&c.part, &c.tags, None) {
                        if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
                            eprintln!("Aufnahme: Tags für {}: {e}", c.target.display());
                        }
                    }
                }
                if c.target.exists() {
                    let base = c.target.with_extension("");
                    c.target = template::unique(&base, &self.raw_ext, &|p| self.taken(p));
                }
                match std::fs::rename(&c.part, &c.target) {
                    Ok(()) => lock(&self.out).finished.push(c.target),
                    Err(e) => self.error = Some(format!("{}: {e}", c.target.display())),
                }
            }
            RecordFormat::Convert(f) => self.convert(c.target, c.part, c.tags, f),
        }
    }

    /// Rohdatei im Hintergrund umwandeln.
    fn convert(&mut self, target: PathBuf, part: PathBuf, tags: TagFields, f: Format) {
        let out = self.out.clone();
        {
            let mut o = lock(&out);
            o.converting += 1;
            o.reserved.insert(target.clone());
        }
        let opts = jam_convert::Options {
            format: f,
            folder: self.opts.folder.clone(),
            template: String::new(),
            sample_rate: None,
            jobs: 1,
            unknown: self.opts.unknown.clone(),
            encoders: self.opts.encoders.clone(),
            external: self.opts.external,
            bits: 0,
            dither: true,
        };
        let raw_ext = self.raw_ext.clone();
        let spawned = std::thread::Builder::new()
            .name("jam-net-record-convert".into())
            .spawn(move || {
                let cancel = AtomicBool::new(false);
                let r = jam_convert::job::convert(
                    &part,
                    &target,
                    &opts,
                    &tags,
                    None,
                    &mut |_| {},
                    &cancel,
                );
                let mut o = lock(&out);
                o.converting -= 1;
                o.reserved.remove(&target);
                match r {
                    Ok(()) => {
                        let _ = std::fs::remove_file(&part);
                        o.finished.push(target);
                    }
                    Err(e) => {
                        // Rohdaten behalten
                        let base = target.with_extension("");
                        let keep = template::unique(&base, &raw_ext, &|p| {
                            p.exists() || o.reserved.contains(p)
                        });
                        let e = match e {
                            jam_convert::job::JobError::Failed(s) => s,
                            jam_convert::job::JobError::Cancelled => "abgebrochen".into(),
                        };
                        eprintln!("Aufnahme: Umwandeln von {}: {e}", target.display());
                        o.error = Some(e);
                        if std::fs::rename(&part, &keep).is_ok() {
                            o.finished.push(keep);
                        }
                    }
                }
            });
        if let Err(e) = spawned {
            let mut o = lock(&self.out);
            o.converting -= 1;
            o.error = Some(e.to_string());
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jam-net-rec-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn files(d: &Path) -> Vec<String> {
        let mut v = Vec::new();
        let mut stack = vec![d.to_path_buf()];
        while let Some(p) = stack.pop() {
            for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    stack.push(e.path());
                } else {
                    v.push(
                        e.path()
                            .strip_prefix(d)
                            .unwrap()
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
        v.sort();
        v
    }

    #[test]
    fn split_names_part_and_no_overwrite() {
        let d = dir("split");
        std::fs::create_dir_all(d.join("Sender")).unwrap();
        std::fs::write(d.join("Sender/A - Zwei.mp3"), b"alt").unwrap();
        let mut r = Recorder::new(
            RecordOptions::new(d.clone()),
            "mp3",
            "http://127.0.0.1/x",
            "Sender".into(),
            Some("A - Eins".into()),
        );
        r.write(b"eins");
        assert_eq!(
            r.status().file,
            Some(d.join("Sender/A - Eins.mp3")),
            "laufende Datei"
        );
        assert!(d.join("Sender/A - Eins.mp3.part").exists());
        r.title("A - Eins"); // gleicher Titel: keine neue Datei
        r.write(b"!");
        r.title("A - Zwei");
        r.write(b"zwei");
        r.finish();
        assert_eq!(
            files(&d),
            [
                "Sender/A - Eins.mp3",
                "Sender/A - Zwei (2).mp3",
                "Sender/A - Zwei.mp3"
            ]
        );
        let one = std::fs::read(d.join("Sender/A - Eins.mp3")).unwrap();
        let n = crate::id3::tag_len(&one).unwrap();
        assert_eq!(&one[n..], b"eins!");
        assert_eq!(crate::id3::display(&one[..n]).as_deref(), Some("A - Eins"));
        assert_eq!(
            std::fs::read(d.join("Sender/A - Zwei.mp3")).unwrap(),
            b"alt"
        );
        let st = r.status();
        assert!(!st.active);
        assert_eq!(st.bytes, 9);
        assert_eq!(st.finished.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn discard_first_and_single_file() {
        let d = dir("discard");
        let mut o = RecordOptions::new(d.clone());
        o.discard_first = true;
        let mut r = Recorder::new(o, "aac", "u", "S".into(), Some("X - 1".into()));
        r.write(b"verworfen");
        r.title("X - 2");
        r.write(b"ganz");
        r.finish();
        assert_eq!(files(&d), ["S/X - 2.aac"]);
        // ohne Aufteilen: eine Datei „Sender Datum Uhrzeit“
        let d2 = dir("single");
        let mut o = RecordOptions::new(d2.clone());
        o.split = false;
        let mut r = Recorder::new(o, "mp3", "u", "S".into(), Some("X - 1".into()));
        r.write(b"a");
        r.title("X - 2");
        r.write(b"b");
        r.finish();
        let f = files(&d2);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].starts_with("S/S 20") && f[0].ends_with(".mp3"),
            "{f:?}"
        );
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    /// Y6: nur den laufenden Titel aufnehmen; der nächste Wechsel beendet die Aufnahme
    /// (roh sofort, Ogg an der nächsten Seite).
    #[test]
    fn single_track_ends_at_next_title() {
        let d = dir("single-track");
        let mut o = RecordOptions::new(d.clone());
        o.single = true;
        o.split = false;
        o.discard_first = true;
        let mut r = Recorder::new(o, "mp3", "u", "S".into(), Some("X - 1".into()));
        r.write(b"laufend");
        assert!(r.status().single);
        r.title("X - 2");
        assert!(!r.active());
        r.write(b"danach");
        assert_eq!(files(&d), ["S/X - 1.mp3"]);
        assert!(std::fs::read(d.join("S/X - 1.mp3"))
            .unwrap()
            .ends_with(b"laufend"));
        // Ogg: die Seite nach dem Wechsel gehört nicht mehr dazu
        use crate::ogg::tests::page;
        let d2 = dir("single-ogg");
        let mut o = RecordOptions::new(d2.clone());
        o.single = true;
        let mut r = Recorder::new(o, "ogg", "u", "S".into(), Some("A - 1".into()));
        let mut h = crate::ogg::Headers::default();
        let pages: Vec<Page> = [
            page(true, 0, 0, b"id"),
            page(false, 0, 1, b"setup"),
            page(false, 100, 2, b"a1"),
            page(false, 200, 3, b"a2"),
        ]
        .into_iter()
        .map(Page)
        .collect();
        for p in &pages[..3] {
            let hd = h.observe(p);
            r.page(p, hd, h.bytes());
        }
        r.title("A - 2");
        assert!(r.active(), "Ogg: bis zur nächsten Seite");
        let hd = h.observe(&pages[3]);
        r.page(&pages[3], hd, h.bytes());
        assert!(!r.active());
        assert_eq!(files(&d2), ["S/A - 1.ogg"]);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    #[test]
    fn ogg_splits_at_page_with_headers() {
        use crate::ogg::tests::page;
        let d = dir("ogg");
        let mut r = Recorder::new(
            RecordOptions::new(d.clone()),
            "ogg",
            "u",
            "S".into(),
            Some("A - 1".into()),
        );
        let mut h = crate::ogg::Headers::default();
        let pages: Vec<Page> = [
            page(true, 0, 0, b"id"),
            page(false, 0, 1, b"setup"),
            page(false, 100, 2, b"a1"),
            page(false, 200, 3, b"a2"),
        ]
        .into_iter()
        .map(Page)
        .collect();
        for p in &pages[..3] {
            let hd = h.observe(p);
            r.page(p, hd, h.bytes());
        }
        r.title("A - 2");
        let hd = h.observe(&pages[3]);
        r.page(&pages[3], hd, h.bytes());
        r.finish();
        assert_eq!(files(&d), ["S/A - 1.ogg", "S/A - 2.ogg"]);
        let two = std::fs::read(d.join("S/A - 2.ogg")).unwrap();
        // Kopfseiten, dann die Seite nach dem Titelwechsel (Tags nicht lesbar: keine echte
        // Vorbis-Datei, bleibt unverändert)
        assert_eq!(
            two,
            [pages[0].0.clone(), pages[1].0.clone(), pages[3].0.clone()].concat()
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unwritable_folder_stops_with_error() {
        let d = dir("ro");
        std::fs::create_dir_all(&d).unwrap();
        // eine Datei, wo der Ordner hin soll
        std::fs::write(d.join("S"), b"").unwrap();
        let mut r = Recorder::new(RecordOptions::new(d.clone()), "mp3", "u", "S".into(), None);
        r.write(b"x");
        let st = r.status();
        assert!(!st.active);
        assert!(st.error.is_some());
        assert_eq!(files(&d), ["S"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
