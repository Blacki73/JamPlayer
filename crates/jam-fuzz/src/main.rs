//! `jam-fuzz` – eigene Fuzzing-Harness (H1, Rückfrage 436).
//!
//! ```text
//! jam-fuzz list
//! jam-fuzz [ZIEL…|all] [--secs S] [--seed N] [--jobs J] [--timeout T] [--rss-mb M] [--out DIR]
//! jam-fuzz run ZIEL FUND…        # Fund erneut ausführen (Panik wird sichtbar)
//! ```
//!
//! Jedes Ziel läuft in einem Kindprozess (`jam-fuzz child …`). Der Elternprozess wacht über
//! Abstürze (Exit-Code ≠ 0, Signal), Hänger (aktuelle Eingabe länger als `--timeout` Sekunden
//! unverändert) und Speicher (RSS über `--rss-mb`), legt die auslösende Eingabe unter
//! `OUT/findings/` ab und startet das Ziel für die Restzeit mit neuem Startwert neu.
//! Exit-Code 1, wenn es Funde gab.
#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

static PANICS: AtomicU64 = AtomicU64::new(0);

use jam_fuzz::{fuzz_child, read_case, sig, targets, Target};

struct Opts {
    names: Vec<String>,
    secs: f64,
    seed: u64,
    jobs: usize,
    timeout: f64,
    rss_mb: u64,
    out: PathBuf,
}

fn usage() -> ExitCode {
    eprintln!(
        "jam-fuzz list | jam-fuzz [ZIEL…|all] [--secs S] [--seed N] [--jobs J] [--timeout T] \
         [--rss-mb M] [--out DIR] | jam-fuzz run ZIEL FUND…"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("list") => {
            for t in targets::TARGETS {
                println!("{:<16} {}", t.name, t.about);
            }
            ExitCode::SUCCESS
        }
        Some("child") => child(&args[1..]),
        Some("run") => replay(&args[1..]),
        Some("-h" | "--help") => usage(),
        _ => match parse(&args) {
            Some(o) => parent(o),
            None => usage(),
        },
    }
}

fn parse(args: &[String]) -> Option<Opts> {
    let mut o = Opts {
        names: Vec::new(),
        secs: 10.0,
        seed: 1,
        jobs: std::thread::available_parallelism().map_or(2, |n| n.get()),
        timeout: 10.0,
        rss_mb: 1536,
        out: PathBuf::from("target/fuzz"),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--secs" => o.secs = it.next()?.parse().ok()?,
            "--seed" => o.seed = it.next()?.parse().ok()?,
            "--jobs" => o.jobs = it.next()?.parse::<usize>().ok()?.max(1),
            "--timeout" => o.timeout = it.next()?.parse().ok()?,
            "--rss-mb" => o.rss_mb = it.next()?.parse().ok()?,
            "--out" => o.out = PathBuf::from(it.next()?),
            "all" => o
                .names
                .extend(targets::TARGETS.iter().map(|t| t.name.to_owned())),
            n if !n.starts_with('-') => o.names.push(n.to_owned()),
            _ => return None,
        }
    }
    if o.names.is_empty() {
        o.names
            .extend(targets::TARGETS.iter().map(|t| t.name.to_owned()));
    }
    for n in &o.names {
        if targets::find(n).is_none() {
            eprintln!("jam-fuzz: unbekanntes Ziel „{n}“ (jam-fuzz list)");
            return None;
        }
    }
    Some(o)
}

/// `child ZIEL SEKUNDEN STARTWERT ARBEITSORDNER`
fn child(args: &[String]) -> ExitCode {
    let (Some(t), Some(secs), Some(seed), Some(work)) = (
        args.first().and_then(|n| targets::find(n)),
        args.get(1).and_then(|s| s.parse::<f64>().ok()),
        args.get(2).and_then(|s| s.parse::<u64>().ok()),
        args.get(3),
    ) else {
        return usage();
    };
    let s = fuzz_child(t, Path::new(work), seed, secs);
    println!("{} {}", s.execs, s.corpus);
    ExitCode::SUCCESS
}

fn replay(args: &[String]) -> ExitCode {
    let Some(t) = args.first().and_then(|n| targets::find(n)) else {
        return usage();
    };
    let work = std::env::temp_dir().join(format!("jam-fuzz-run-{}", std::process::id()));
    let _ = fs::create_dir_all(&work);
    // Paniken zählen, auch die im Programm abgefangenen (jam_core::guard)
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        PANICS.fetch_add(1, Ordering::Relaxed);
        default(info);
    }));
    let mut bad = 0;
    for case in &args[1..] {
        match read_case(Path::new(case)) {
            Ok(inp) => {
                let before = PANICS.load(Ordering::Relaxed);
                let r =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (t.run)(&inp, &work)));
                let n = PANICS.load(Ordering::Relaxed) - before;
                match r {
                    Ok(s) if n == 0 => println!("{case}: ohne Panik (Signatur {s:016x})"),
                    Ok(_) => {
                        bad += 1;
                        println!("{case}: {n} Panik(en), im Programm abgefangen");
                    }
                    Err(_) => {
                        bad += 1;
                        println!("{case}: PANIK");
                    }
                }
            }
            Err(e) => eprintln!("{case}: {e}"),
        }
    }
    let _ = fs::remove_dir_all(&work);
    if bad > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

struct Job {
    target: &'static Target,
    work: PathBuf,
    child: Option<Child>,
    started: Instant,
    end: Instant,
    restarts: u32,
    execs: u64,
    corpus: usize,
    known: u64,
    findings: Vec<String>,
    last_cur: Option<SystemTime>,
    last_change: Instant,
}

const MAX_RESTARTS: u32 = 20;
/// Zeit für Startdateien (Encoder) vor der ersten Eingabe.
const STARTUP_GRACE: Duration = Duration::from_secs(120);

fn spawn(job: &mut Job, o: &Opts) -> std::io::Result<()> {
    let left = job
        .end
        .saturating_duration_since(Instant::now())
        .as_secs_f64();
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(job.work.join("child.log"))?;
    let _ = fs::remove_file(job.work.join(format!("{}.cur", job.target.name)));
    let _ = fs::remove_file(job.work.join(format!("{}.stat", job.target.name)));
    let seed = o.seed.wrapping_add(u64::from(job.restarts) * 0x1_0000);
    let c = Command::new(std::env::current_exe()?)
        .arg("child")
        .arg(job.target.name)
        .arg(format!("{left:.3}"))
        .arg(seed.to_string())
        .arg(&job.work)
        .env("RUST_BACKTRACE", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()?;
    job.child = Some(c);
    job.started = Instant::now();
    job.last_cur = None;
    job.last_change = Instant::now();
    Ok(())
}

fn read_stat(job: &Job) -> (u64, usize, u64) {
    let p = job.work.join(format!("{}.stat", job.target.name));
    let s = fs::read_to_string(p).unwrap_or_default();
    let mut it = s.split_whitespace();
    (
        it.next().and_then(|x| x.parse().ok()).unwrap_or(0),
        it.next().and_then(|x| x.parse().ok()).unwrap_or(0),
        it.next().and_then(|x| x.parse().ok()).unwrap_or(0),
    )
}

fn rss_mb(pid: u32) -> u64 {
    let s = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
        .map_or(0, |kb| kb / 1024)
}

/// Letzte Zeilen des Kindprotokolls (Panikmeldung).
fn log_tail(work: &Path) -> String {
    let Ok(mut f) = File::open(work.join("child.log")) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(4096)));
    let mut s = String::new();
    let _ = f.read_to_string(&mut s);
    s
}

/// Ort der Panik aus dem Protokoll (`panicked at datei:zeile:spalte`), sonst die Art.
fn panic_site(tail: &str, kind: &str) -> String {
    tail.lines()
        .rev()
        .find_map(|l| l.split("panicked at ").nth(1))
        .map(|s| s.trim_end_matches(':').to_owned())
        .unwrap_or_else(|| kind.to_owned())
}

fn record(job: &mut Job, o: &Opts, kind: &str, seen: &mut HashSet<(String, String)>) {
    let cur = job.work.join(format!("{}.cur", job.target.name));
    let tail = log_tail(&job.work);
    let site = panic_site(&tail, kind);
    let dir = o.out.join("findings");
    let _ = fs::create_dir_all(&dir);
    let data = fs::read(&cur).unwrap_or_default();
    let name = format!("{}-{kind}-{:08x}", job.target.name, sig(&site) as u32);
    let new = seen.insert((job.target.name.to_owned(), site.clone()));
    if new {
        let _ = fs::write(dir.join(format!("{name}.case")), &data);
        let _ = fs::write(dir.join(format!("{name}.txt")), &tail);
        job.findings
            .push(format!("{kind}: {site} → {}", dir.join(&name).display()));
        eprintln!(
            "jam-fuzz: FUND {} {kind}: {site}\n  Eingabe: {}.case",
            job.target.name,
            dir.join(&name).display()
        );
    }
}

fn parent(o: Opts) -> ExitCode {
    let secs = Duration::from_secs_f64(o.secs.max(0.1));
    let _ = fs::create_dir_all(&o.out);
    let mut seen = HashSet::new();
    let mut queue: Vec<Job> = o
        .names
        .iter()
        .filter_map(|n| targets::find(n))
        .map(|t| {
            let work = o.out.join("work").join(t.name);
            let _ = fs::create_dir_all(&work);
            let _ = fs::remove_file(work.join("child.log"));
            Job {
                target: t,
                work,
                child: None,
                started: Instant::now(),
                end: Instant::now(),
                restarts: 0,
                execs: 0,
                corpus: 0,
                known: 0,
                findings: Vec::new(),
                last_cur: None,
                last_change: Instant::now(),
            }
        })
        .collect();
    queue.reverse();
    let mut running: Vec<Job> = Vec::new();
    let mut done: Vec<Job> = Vec::new();
    let timeout = Duration::from_secs_f64(o.timeout.max(0.5));
    let t0 = Instant::now();
    while !queue.is_empty() || !running.is_empty() {
        while running.len() < o.jobs {
            let Some(mut j) = queue.pop() else { break };
            j.end = Instant::now() + secs;
            if let Err(e) = spawn(&mut j, &o) {
                eprintln!("jam-fuzz: {}: Start fehlgeschlagen: {e}", j.target.name);
                j.findings.push(format!("Start fehlgeschlagen: {e}"));
                done.push(j);
                continue;
            }
            running.push(j);
        }
        std::thread::sleep(Duration::from_millis(50));
        let mut k = 0;
        while k < running.len() {
            let j = &mut running[k];
            let Some(c) = j.child.as_mut() else {
                k += 1;
                continue;
            };
            let mut kind: Option<&str> = None;
            let mut finished = false;
            match c.try_wait() {
                Ok(Some(st)) => {
                    if st.success() {
                        finished = true;
                    } else {
                        kind = Some(if st.code().is_some() {
                            "panic"
                        } else {
                            "crash"
                        });
                    }
                }
                Ok(None) => {
                    let cur = j.work.join(format!("{}.cur", j.target.name));
                    let m = fs::metadata(&cur).and_then(|m| m.modified()).ok();
                    if m != j.last_cur {
                        j.last_cur = m;
                        j.last_change = Instant::now();
                    }
                    let limit = if j.last_cur.is_none() {
                        STARTUP_GRACE
                    } else {
                        timeout
                    };
                    if j.last_change.elapsed() > limit {
                        kind = Some("hang");
                    } else if rss_mb(c.id()) > o.rss_mb {
                        kind = Some("oom");
                    }
                    if kind.is_some() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                }
                Err(_) => finished = true,
            }
            if !finished && kind.is_none() {
                k += 1;
                continue;
            }
            let (e, n, kn) = read_stat(j);
            j.execs += e;
            j.corpus = j.corpus.max(n);
            j.known += kn;
            j.child = None;
            if let Some(kind) = kind {
                record(j, &o, kind, &mut seen);
                j.restarts += 1;
                if Instant::now() + Duration::from_millis(300) < j.end && j.restarts < MAX_RESTARTS
                {
                    let mut j = running.swap_remove(k);
                    if spawn(&mut j, &o).is_ok() {
                        running.push(j);
                    } else {
                        done.push(j);
                    }
                    continue;
                }
            }
            done.push(running.swap_remove(k));
        }
    }
    let total = t0.elapsed().as_secs_f64();
    done.sort_by_key(|j| {
        targets::TARGETS
            .iter()
            .position(|t| t.name == j.target.name)
            .unwrap_or(0)
    });
    let mut report = format!(
        "jam-fuzz: {} Ziele, je {:.1} s, Startwert {}, {} gleichzeitig, gesamt {:.1} s\n\
         {:<16} {:>10} {:>9} {:>7} {:>5} {:>8}\n",
        done.len(),
        o.secs,
        o.seed,
        o.jobs,
        total,
        "Ziel",
        "Ausführ.",
        "je s",
        "Korpus",
        "Funde",
        "bekannt"
    );
    let mut findings = 0;
    for j in &done {
        report.push_str(&format!(
            "{:<16} {:>10} {:>9.0} {:>7} {:>5} {:>8}\n",
            j.target.name,
            j.execs,
            j.execs as f64 / o.secs.max(0.1),
            j.corpus,
            j.findings.len(),
            j.known
        ));
        for f in &j.findings {
            report.push_str(&format!("    {f}\n"));
        }
        findings += j.findings.len();
    }
    print!("{report}");
    let _ = fs::write(o.out.join("summary.txt"), &report);
    if findings > 0 {
        eprintln!(
            "jam-fuzz: {findings} Fund(e) – siehe {}",
            o.out.join("findings").display()
        );
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
