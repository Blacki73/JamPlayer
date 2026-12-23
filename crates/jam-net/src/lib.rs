//! Netz für JamPlayer: Internetradio (Y1), Stream-Aufnahme (Y3), Scrobbling (Y4), Podcasts (Y5).
//!
//! - [`http`]: kleiner HTTP/1.0-Client über TCP bzw. TLS (rustls mit ring, Zertifikate des
//!   Systems über `rustls-native-certs`), Weiterleitungen, Shoutcast-`ICY 200 OK`.
//! - [`icy`]: ICY-Metadaten (`icy-metaint`, `StreamTitle`).
//! - [`radio`]: [`Radio`] öffnet Radio-Adressen für die Engine (Playlists auflösen,
//!   Ringpuffer, Wiederverbinden) und meldet Sender, Titel, Bitrate und Füllstand.
//! - [`hls`], [`hlslive`], [`ts`], [`id3`]: HLS-Radio (Y2): Playlists, Live-Neuladen,
//!   MPEG-TS-Demultiplexer, Titel aus ID3.
//! - [`record`], [`ogg`]: Stream-Aufnahme (Y3): Rohdaten bzw. über den Konverter, eine Datei
//!   je Titel, Ogg an Seitengrenzen mit Kopfseiten.
//! - [`radiobrowser`], [`dns`], [`logos`]: Sendersuche über radio-browser.info (Y3b):
//!   Serverwahl per DNS (mit Rückwärtsauflösung), Abfragen, Senderlogos auf der Platte.
//! - [`scrobble`], [`md5`]: Scrobbling (Y4) an ListenBrainz, Last.fm und Libre.fm mit
//!   Hörzeit-Regeln und Warteschlange auf der Platte.
//! - [`podcast`], [`httpseek`]: Podcasts (Y5): RSS/Atom, OPML, Abos mit Status und Position,
//!   Abruf mit ETag, Downloads mit `.part`; spulbare HTTP-Dateien über `Range`-Anfragen.
#![forbid(unsafe_code)]

pub mod dns;
pub mod fmp4;
pub mod hls;
pub mod hlslive;
pub mod http;
pub mod httpseek;
pub mod icy;
pub mod id3;
pub mod logos;
pub mod md5;
pub mod ogg;
pub mod podcast;
pub mod radio;
pub mod radiobrowser;
pub mod record;
pub mod scrobble;
pub mod ts;
pub mod url;

pub use http::{Client, HttpError, Response};
pub use logos::LogoCache;
pub use radio::{LinkState, Radio, RadioSettings, StreamStatus};
pub use radiobrowser::{
    Category, CategoryKind, Discovery, Query, RadioBrowser, RbError, Station, Top,
};
pub use record::{RecordFormat, RecordOptions, RecordStatus};
pub use url::Url;

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
