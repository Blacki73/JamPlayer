//! S13 (BUG-070): Geräteliste ordnen und kürzen.
//!
//! ALSA meldet über seine Hinweise jeden PCM-Namen: Erweiterungen (`null`, `lavrate`, `speex`,
//! `upmix` …), je Karte `hw`, `plughw`, `dmix`, `front`, `surround*`, `iec958`, `usbstream`, und
//! cpal ergänzt `hw`/`plughw` nochmals mit Kartennummer. [`classify`] ordnet diese Namen:
//!
//! 1. Systemstandard (`default`),
//! 2. Soundserver (`pipewire`, `pulse`; nur wenn gemeldet),
//! 3. je Kartenausgang ein Eintrag „<Karte> – <Ausgang>“ über `plughw:CARD=<Name>,DEV=<n>`,
//! 4. je Kartenausgang „direkt, bit-genau“ (`hw:`),
//! 5. alle übrigen Namen.
//!
//! Immer weg: `hw`/`plughw` mit Kartennummer, wenn derselbe Ausgang mit Kartennamen vorhanden
//! ist, und `usbstream`. Die kurze Liste ([`short_list`]) enthält nur 1–3 und ein gespeichertes
//! Gerät, das sonst fehlen würde.

/// Art eines Eintrags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceKind {
    /// `default` – Systemstandard
    Default,
    /// Soundserver über sein ALSA-Modul (`pipewire`, `pulse`)
    Server,
    /// Kartenausgang mit Umwandlung (`plughw:`)
    Output,
    /// Kartenausgang direkt, bit-genau (`hw:`); sperrt den Ausgang für andere Programme und
    /// läuft am Soundserver vorbei
    Direct,
    /// übrige ALSA-Namen (Erweiterungen, `dmix`, `front`, `surround*` …)
    Other,
}

/// Name und Kennung eines Ausgabegeräts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceEntry {
    /// Kennung für [`crate::DeviceOutput::open`] (z. B. `alsa:plughw:CARD=Generic,DEV=0`)
    pub id: String,
    /// lesbarer Name (bei Kartenausgängen „<Karte> – <Ausgang>“)
    pub name: String,
    /// Standardgerät des Systems
    pub is_default: bool,
    /// Art (Reihenfolge der Liste)
    pub kind: DeviceKind,
}

/// Rohdaten aus der Aufzählung: Kennung und ALSA-Beschreibung (mehrzeilig).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDevice {
    pub id: String,
    pub desc: Option<String>,
}

const HOST: &str = "alsa:";

/// `hw:CARD=X,DEV=n` bzw. `plughw:…` zerlegt: (Präfix, Karte, Gerät).
fn card_dev(pcm: &str) -> Option<(&str, &str, &str)> {
    let (prefix, rest) = pcm.split_once(':')?;
    if prefix != "hw" && prefix != "plughw" {
        return None;
    }
    let mut card = None;
    let mut dev = None;
    for part in rest.split(',') {
        match part.split_once('=') {
            Some(("CARD", c)) => card = Some(c),
            Some(("DEV", d)) => dev = Some(d),
            _ => return None,
        }
    }
    Some((prefix, card?, dev?))
}

fn first_line(desc: Option<&str>) -> Option<&str> {
    desc.and_then(|d| d.lines().next())
        .map(str::trim)
        .filter(|l| !l.is_empty())
}

/// „Karte, Ausgang“ → „Karte – Ausgang“.
fn readable(desc: Option<&str>, pcm: &str) -> String {
    match first_line(desc) {
        Some(l) => match l.split_once(", ") {
            Some((card, out)) if !out.trim().is_empty() => format!("{card} – {}", out.trim()),
            _ => l.to_owned(),
        },
        None => pcm.to_owned(),
    }
}

fn is_numeric(card: &str) -> bool {
    !card.is_empty() && card.bytes().all(|b| b.is_ascii_digit())
}

/// Ordnet die gemeldeten Geräte (siehe Moduldoku); `default_id` = Kennung des Standardgeräts.
pub fn classify(raw: &[RawDevice], default_id: Option<&str>) -> Vec<DeviceEntry> {
    let pcm_of = |id: &str| id.strip_prefix(HOST).unwrap_or(id).to_owned();
    // benannte Kartenausgänge (Präfix, Gerät, erste Zeile) für das Ausblenden der Nummern
    let named: Vec<(String, String, Option<String>)> = raw
        .iter()
        .filter_map(|r| {
            let pcm = pcm_of(&r.id);
            let (p, c, d) = card_dev(&pcm)?;
            (!is_numeric(c)).then(|| {
                (
                    p.to_owned(),
                    d.to_owned(),
                    first_line(r.desc.as_deref()).map(str::to_owned),
                )
            })
        })
        .collect();
    let mut out: Vec<DeviceEntry> = Vec::new();
    for r in raw {
        let pcm = pcm_of(&r.id);
        let desc = r.desc.as_deref();
        let base = pcm.split(':').next().unwrap_or("");
        if base == "usbstream" {
            continue;
        }
        let (kind, name) = if pcm == "default" {
            (DeviceKind::Default, readable(desc, &pcm))
        } else if pcm == "pipewire" {
            (DeviceKind::Server, "PipeWire".to_owned())
        } else if pcm == "pulse" {
            (DeviceKind::Server, "PulseAudio".to_owned())
        } else if let Some((p, c, d)) = card_dev(&pcm) {
            if is_numeric(c) {
                let line = first_line(desc).map(str::to_owned);
                if named
                    .iter()
                    .any(|(np, nd, nl)| np == p && nd == d && (nl == &line || line.is_none()))
                {
                    continue;
                }
            }
            let kind = if p == "plughw" {
                DeviceKind::Output
            } else {
                DeviceKind::Direct
            };
            (kind, readable(desc, &pcm))
        } else {
            let name = first_line(desc).map_or_else(|| pcm.clone(), str::to_owned);
            (DeviceKind::Other, name)
        };
        let id = if r.id.starts_with(HOST) {
            r.id.clone()
        } else {
            format!("{HOST}{pcm}")
        };
        if out.iter().any(|e| e.id == id) {
            continue;
        }
        out.push(DeviceEntry {
            is_default: default_id == Some(id.as_str()),
            id,
            name,
            kind,
        });
    }
    // stabile Ordnung nach Art; innerhalb der Art wie gemeldet
    out.sort_by_key(|e| e.kind);
    out
}

/// Kurze Liste: Systemstandard, Soundserver, Kartenausgänge; dazu `saved`, wenn es sonst
/// fehlen würde (aus der vollen Liste oder als bloße Kennung).
pub fn short_list(all: &[DeviceEntry], saved: Option<&str>) -> Vec<DeviceEntry> {
    let mut v: Vec<DeviceEntry> = all
        .iter()
        .filter(|e| e.kind <= DeviceKind::Output)
        .cloned()
        .collect();
    if let Some(s) = saved {
        if !v.iter().any(|e| e.id == s) {
            if let Some(e) = all.iter().find(|e| e.id == s) {
                v.push(e.clone());
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: &str, desc: &str) -> RawDevice {
        RawDevice {
            id: format!("alsa:{id}"),
            desc: (!desc.is_empty()).then(|| desc.to_owned()),
        }
    }

    /// Feste Liste nach dem Muster aus BUG-070 (System mit PipeWire, USB-Kopfhörer und
    /// Onboard-Karte mit HDMI), selbst zusammengestellt.
    fn sample() -> Vec<RawDevice> {
        let mut v = vec![
            raw(
                "null",
                "Discard all samples (playback) or generate zero samples (capture)",
            ),
            raw(
                "lavrate",
                "Rate Converter Plugin Using Libav/FFmpeg Library",
            ),
            raw(
                "samplerate",
                "Rate Converter Plugin Using Samplerate Library",
            ),
            raw("speexrate", "Rate Converter Plugin Using Speex Resampler"),
            raw("jack", "JACK Audio Connection Kit"),
            raw("oss", "Open Sound System"),
            raw("pipewire", "PipeWire Sound Server"),
            raw("pulse", "PulseAudio Sound Server"),
            raw(
                "speex",
                "Plugin using Speex DSP (resample, agc, denoise, echo, dereverb)",
            ),
            raw("upmix", "Plugin for channel upmix (4,6,8)"),
            raw(
                "vdownmix",
                "Plugin for channel downmix (stereo) with a simple spacialization",
            ),
            raw(
                "default",
                "Default ALSA Output (currently PipeWire Media Server)",
            ),
        ];
        for (card, cname, devs) in [
            ("Nova7", "Arctis Nova 7", vec![("0", "USB Audio")]),
            (
                "Generic",
                "HD-Audio Generic",
                vec![("0", "ALC1220 Analog"), ("3", "HDMI 0")],
            ),
        ] {
            for (d, dname) in &devs {
                let first = format!("{cname}, {dname}");
                v.push(raw(
                    &format!("hw:CARD={card},DEV={d}"),
                    &format!("{first}\nDirect hardware device without any conversions"),
                ));
                v.push(raw(
                    &format!("plughw:CARD={card},DEV={d}"),
                    &format!("{first}\nHardware device with all software conversions"),
                ));
            }
            v.push(raw(
                &format!("sysdefault:CARD={card}"),
                &format!("{cname}\nDefault Audio Device"),
            ));
            v.push(raw(
                &format!("front:CARD={card},DEV=0"),
                &format!("{cname}\nFront output / input"),
            ));
            for s in ["surround21", "surround40", "surround51", "surround71"] {
                v.push(raw(
                    &format!("{s}:CARD={card},DEV=0"),
                    &format!("{cname}\n{s} output"),
                ));
            }
            v.push(raw(
                &format!("iec958:CARD={card},DEV=0"),
                &format!("{cname}\nIEC958 (S/PDIF) Digital Audio Output"),
            ));
            v.push(raw(
                &format!("dmix:CARD={card},DEV=0"),
                &format!("{cname}\nDirect sample mixing device"),
            ));
            v.push(raw(
                &format!("usbstream:CARD={card}"),
                &format!("{cname}\nUSB Stream Output"),
            ));
        }
        v.push(raw(
            "hdmi:CARD=Generic,DEV=0",
            "HD-Audio Generic, HDMI 0\nHDMI Audio Output",
        ));
        // von cpal mit Kartennummer ergänzt
        for (n, first) in [
            ("0", "Arctis Nova 7, USB Audio"),
            ("1", "HD-Audio Generic, ALC1220 Analog"),
        ] {
            v.push(raw(
                &format!("hw:CARD={n},DEV=0"),
                &format!("{first}\nDirect hardware device without any conversions"),
            ));
            v.push(raw(
                &format!("plughw:CARD={n},DEV=0"),
                &format!("{first}\nHardware device with all software conversions"),
            ));
        }
        v.push(raw(
            "plughw:CARD=1,DEV=3",
            "HD-Audio Generic, HDMI 0\nHardware device with all software conversions",
        ));
        // Karte nur mit Nummer bekannt (kein benannter Hinweis)
        v.push(raw(
            "plughw:CARD=2,DEV=0",
            "Loopback, Loopback PCM\nHardware device with all software conversions",
        ));
        v
    }

    #[test]
    fn short_list_one_entry_per_output() {
        let all = classify(&sample(), Some("alsa:default"));
        let short = short_list(&all, None);
        let shown: Vec<(&str, &str)> = short
            .iter()
            .map(|e| (e.id.as_str(), e.name.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                (
                    "alsa:default",
                    "Default ALSA Output (currently PipeWire Media Server)"
                ),
                ("alsa:pipewire", "PipeWire"),
                ("alsa:pulse", "PulseAudio"),
                ("alsa:plughw:CARD=Nova7,DEV=0", "Arctis Nova 7 – USB Audio"),
                (
                    "alsa:plughw:CARD=Generic,DEV=0",
                    "HD-Audio Generic – ALC1220 Analog"
                ),
                (
                    "alsa:plughw:CARD=Generic,DEV=3",
                    "HD-Audio Generic – HDMI 0"
                ),
                ("alsa:plughw:CARD=2,DEV=0", "Loopback – Loopback PCM"),
            ]
        );
        assert!(short[0].is_default && short.iter().skip(1).all(|e| !e.is_default));
    }

    #[test]
    fn all_list_direct_then_rest_without_duplicates() {
        let all = classify(&sample(), None);
        let direct: Vec<&str> = all
            .iter()
            .filter(|e| e.kind == DeviceKind::Direct)
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(
            direct,
            [
                "alsa:hw:CARD=Nova7,DEV=0",
                "alsa:hw:CARD=Generic,DEV=0",
                "alsa:hw:CARD=Generic,DEV=3",
            ]
        );
        // Ordnung nach Art
        assert!(all.windows(2).all(|w| w[0].kind <= w[1].kind));
        // Kartennummern mit benanntem Gegenstück und usbstream nie
        for gone in [
            "alsa:hw:CARD=0,DEV=0",
            "alsa:plughw:CARD=0,DEV=0",
            "alsa:hw:CARD=1,DEV=0",
            "alsa:plughw:CARD=1,DEV=3",
            "alsa:usbstream:CARD=Nova7",
        ] {
            assert!(all.iter().all(|e| e.id != gone), "{gone}");
        }
        // Erweiterungen und Kartennamen nur unter „Alle“
        let other: Vec<&str> = all
            .iter()
            .filter(|e| e.kind == DeviceKind::Other)
            .map(|e| e.id.as_str())
            .collect();
        for want in [
            "alsa:null",
            "alsa:speexrate",
            "alsa:upmix",
            "alsa:jack",
            "alsa:dmix:CARD=Generic,DEV=0",
            "alsa:hdmi:CARD=Generic,DEV=0",
        ] {
            assert!(other.contains(&want), "{want}");
        }
        let null = all.iter().find(|e| e.id == "alsa:null").unwrap();
        assert_eq!(
            null.name,
            "Discard all samples (playback) or generate zero samples (capture)"
        );
    }

    #[test]
    fn saved_device_outside_short_list_stays() {
        let all = classify(&sample(), None);
        let short = short_list(&all, Some("alsa:hw:CARD=Generic,DEV=0"));
        let last = short.last().unwrap();
        assert_eq!(last.id, "alsa:hw:CARD=Generic,DEV=0");
        assert_eq!(last.kind, DeviceKind::Direct);
        assert_eq!(last.name, "HD-Audio Generic – ALC1220 Analog");
        // schon in der kurzen Liste: nicht doppelt
        let n = short_list(&all, Some("alsa:pipewire")).len();
        assert_eq!(n, short_list(&all, None).len());
        // ohne Soundserver keine Servereinträge
        let plain: Vec<RawDevice> = sample()
            .into_iter()
            .filter(|r| r.id != "alsa:pipewire" && r.id != "alsa:pulse")
            .collect();
        let s = short_list(&classify(&plain, None), None);
        assert!(s.iter().all(|e| e.kind != DeviceKind::Server));
    }
}
