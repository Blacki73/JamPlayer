//! Netz für JamPlayer: Internetradio (Y1); später Stream-Aufnahme, Scrobbling, Podcasts.
//!
//! - [`http`]: kleiner HTTP/1.0-Client über TCP bzw. TLS (rustls mit ring, Zertifikate des
//!   Systems über `rustls-native-certs`), Weiterleitungen, Shoutcast-`ICY 200 OK`.
//! - [`icy`]: ICY-Metadaten (`icy-metaint`, `StreamTitle`).
//! - [`radio`]: [`Radio`] öffnet Radio-Adressen für die Engine (Playlists auflösen,
//!   Ringpuffer, Wiederverbinden) und meldet Sender, Titel, Bitrate und Füllstand.
#![forbid(unsafe_code)]

pub mod http;
pub mod icy;
pub mod radio;
pub mod url;

pub use http::{Client, HttpError, Response};
pub use radio::{LinkState, Radio, RadioSettings, StreamStatus};
pub use url::Url;

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
