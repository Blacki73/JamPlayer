//! Tracker-Module MOD/S3M/XM/IT (F4, Rückfrage 394) über `xmrsplayer`.
//!
//! Der Spieler leiht sich das Modul (`XmrsPlayer<'a>`); beide leben deshalb in einem eigenen
//! Thread, der auf Anfrage Blöcke liefert. Ende: erste Wiederholung des Liedes
//! (`set_max_loop_count(1)`), zur Sicherheit spätestens 5 % + 2 s nach der Dauer aus der
//! Zeitleiste. Spulen springt auf den Anfang der Zeile, die die Zielzeit enthält (der Spieler
//! kennt keine feinere Position); die erreichte Position wird zurückgegeben.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use jam_tags::tracker::ModKind;

use crate::error::{AudioError, Result};

/// Ausgaberate.
pub const RATE: u32 = 44_100;
/// Frames je Block.
const CHUNK: usize = 2048;

enum Cmd {
    Next,
    Seek(f64),
}

enum Reply {
    Pcm(Vec<f32>),
    End,
    /// Position nach dem Spulen (Sekunden)
    Pos(f64),
}

/// Geöffnetes Modul.
pub struct Tracker {
    cmd: Sender<Cmd>,
    reply: Receiver<Reply>,
    pub duration: Duration,
    pub kind: ModKind,
    ended: bool,
}

impl Tracker {
    pub fn open(path: &Path, kind: ModKind) -> Result<Tracker> {
        let bytes = std::fs::read(path)?;
        let (cmd_tx, cmd_rx) = channel::<Cmd>();
        let (rep_tx, rep_rx) = channel::<Reply>();
        let (info_tx, info_rx) = channel::<std::result::Result<Duration, String>>();
        std::thread::Builder::new()
            .name("jam-audio-mod".into())
            .spawn(move || worker(kind, bytes, info_tx, cmd_rx, rep_tx))?;
        let duration = info_rx
            .recv()
            .map_err(|_| AudioError::Decode("Modul-Thread beendet".into()))?
            .map_err(AudioError::Decode)?;
        Ok(Tracker {
            cmd: cmd_tx,
            reply: rep_rx,
            duration,
            kind,
            ended: false,
        })
    }

    fn ask(&self, c: Cmd) -> Result<Reply> {
        self.cmd
            .send(c)
            .map_err(|_| AudioError::Decode("Modul-Thread beendet".into()))?;
        self.reply
            .recv()
            .map_err(|_| AudioError::Decode("Modul-Thread beendet".into()))
    }

    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.ended {
            return Ok(false);
        }
        match self.ask(Cmd::Next)? {
            Reply::Pcm(v) => {
                out.extend_from_slice(&v);
                Ok(true)
            }
            Reply::End | Reply::Pos(_) => {
                self.ended = true;
                Ok(false)
            }
        }
    }

    /// Springt in die Nähe von `frame`; gibt die erreichte Position zurück.
    pub fn seek_frame(&mut self, frame: u64) -> Result<u64> {
        self.ended = false;
        match self.ask(Cmd::Seek(frame as f64 / f64::from(RATE)))? {
            Reply::Pos(s) => Ok((s * f64::from(RATE)).round().max(0.0) as u64),
            _ => Ok(frame),
        }
    }
}

fn worker(
    kind: ModKind,
    bytes: Vec<u8>,
    info: Sender<std::result::Result<Duration, String>>,
    cmd: Receiver<Cmd>,
    reply: Sender<Reply>,
) {
    let module = match jam_tags::tracker::load(kind, &bytes) {
        Ok(m) => m,
        Err(e) => {
            let _ = info.send(Err(e));
            return;
        }
    };
    drop(bytes);
    let duration = jam_tags::tracker::duration(&module);
    let limit = ((duration.as_secs_f64() * 1.05 + 2.0) * f64::from(RATE)) as u64;
    let mut player = xmrsplayer::prelude::XmrsPlayer::new(&module, RATE, 0);
    player.set_max_loop_count(1);
    if info.send(Ok(duration)).is_err() {
        return;
    }
    let mut done = 0u64;
    while let Ok(c) = cmd.recv() {
        let r = match c {
            Cmd::Next => {
                let mut v = Vec::with_capacity(CHUNK * 2);
                while v.len() < CHUNK * 2 && done < limit {
                    let Some((l, r)) = player.sample(true) else {
                        break;
                    };
                    v.push(f32::from(l) / 32768.0);
                    v.push(f32::from(r) / 32768.0);
                    done += 1;
                }
                if v.is_empty() {
                    Reply::End
                } else {
                    Reply::Pcm(v)
                }
            }
            Cmd::Seek(s) => {
                player.seek_seconds(s);
                let pos = player.position_seconds();
                done = (pos * f64::from(RATE)) as u64;
                Reply::Pos(pos)
            }
        };
        if reply.send(r).is_err() {
            break;
        }
    }
}
