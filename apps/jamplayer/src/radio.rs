//! Internetradio im Hauptprogramm (Y1): ein [`Radio`] für alle Player, die Anzeige des
//! laufenden ICY-Titels (Hauptfenster, Infobox, Infobereich, MPRIS) und „Adresse öffnen …“.

use std::sync::{Arc, OnceLock};

use jam_audio::Player;
use jam_core::TrackInfo;
use jam_net::{Client, Radio, RadioSettings, StreamStatus};
use jam_skin_engine::TrackData;

static RADIO: OnceLock<Arc<Radio>> = OnceLock::new();

/// Das gemeinsame Radio (beim ersten Aufruf angelegt).
pub fn radio() -> &'static Arc<Radio> {
    RADIO.get_or_init(|| Arc::new(Radio::new(Client::new())))
}

/// Player für Radio-Adressen ausrüsten; Puffer in Sekunden und HLS-Grenze (kbit/s, 0 =
/// keine) aus den Einstellungen.
pub fn attach(player: &Player, buffer_secs: u32, max_kbps: u32) {
    let r = radio();
    r.set_settings(RadioSettings {
        buffer_secs,
        max_kbps: (max_kbps > 0).then_some(max_kbps),
        ..r.settings()
    });
    player.set_stream_opener(r.clone());
}

/// Zustand des Stroms zu einem geöffneten Titel (nur Radio).
pub fn status_of(info: &TrackInfo) -> Option<StreamStatus> {
    if !jam_audio::is_stream_url(&info.path) {
        return None;
    }
    RADIO.get()?.status(info.tag)
}

/// Titeldaten mit den Angaben des Stroms: Titel/Interpret aus `StreamTitle`, sonst der
/// Sendername; Sender als Album, Genre und Bitrate aus den Kopfzeilen.
pub fn apply(t: &mut TrackData, st: &StreamStatus) {
    t.stream = true;
    t.duration_ms = 0;
    if st.stream_title.is_some() {
        t.title = st.title.clone();
        t.artist = st.artist.clone();
    } else if t.title.is_none() {
        t.title = Some(st.station.clone().unwrap_or_else(|| st.url.clone()));
    }
    if st.station.is_some() {
        t.album = st.station.clone();
    }
    if st.genre.is_some() {
        t.genre = st.genre.clone();
    }
    t.bitrate = st.bitrate_kbps;
}

/// Zeile für den Tooltip im Infobereich: Sender und Füllstand des Puffers.
pub fn tooltip_line(st: &StreamStatus) -> String {
    let name = st.station.clone().unwrap_or_else(|| st.url.clone());
    crate::i18n::trf(
        "radio.tooltip",
        &[("station", &name), ("fill", &st.buffer_percent.to_string())],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_prefers_stream_title() {
        let mut t = TrackData {
            title: Some("Eintrag".into()),
            duration_ms: 1,
            ..TrackData::default()
        };
        let mut st = StreamStatus {
            station: Some("Sender".into()),
            bitrate_kbps: Some(96),
            ..StreamStatus::default()
        };
        apply(&mut t, &st);
        assert_eq!(t.title.as_deref(), Some("Eintrag"));
        assert_eq!(t.album.as_deref(), Some("Sender"));
        assert_eq!(t.bitrate_kbps(), 96.0);
        assert!(t.stream && t.duration_ms == 0);
        st.stream_title = Some("A - B".into());
        st.artist = Some("A".into());
        st.title = Some("B".into());
        apply(&mut t, &st);
        assert_eq!(
            (t.artist.as_deref(), t.title.as_deref()),
            (Some("A"), Some("B"))
        );
        // ohne „ - “: alles als Titel
        st.artist = None;
        st.title = Some("Nur Text".into());
        apply(&mut t, &st);
        assert_eq!(
            (t.artist.as_deref(), t.title.as_deref()),
            (None, Some("Nur Text"))
        );
    }
}
