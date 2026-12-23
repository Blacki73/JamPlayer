//! Ogg-Seiten für die Stream-Aufnahme (Y3, RFC 3533): ganze Seiten aus einem Bytestrom
//! herauslösen und die Kopfseiten (Kennung, Kommentar, Setup) merken, damit eine neue Datei
//! mitten im Strom mit denselben Kopfdaten beginnen kann.
//!
//! Aufbau einer Seite: `OggS`, Version, Kopftyp (Bit 1 = Anfang eines logischen Stroms),
//! Granulposition (8 Byte), Seriennummer, Seitennummer, Prüfsumme, Anzahl der Segmente,
//! Segmenttabelle, Nutzdaten. Kopfseiten erkennt man an Granulposition 0 nach der ersten
//! Seite eines Stroms (Vorbis, Opus, FLAC in Ogg).

/// Kopfbytes ohne Segmenttabelle.
const HEAD: usize = 27;

/// Eine ganze Seite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page(pub Vec<u8>);

impl Page {
    /// Anfang eines logischen Stroms (`BOS`).
    pub fn bos(&self) -> bool {
        self.0[5] & 0x02 != 0
    }

    pub fn granule(&self) -> u64 {
        u64::from_le_bytes(self.0[6..14].try_into().expect("Seitenkopf"))
    }
}

/// Löst ganze Seiten aus Stücken eines Stroms; überliest Bytes bis zum nächsten `OggS`.
#[derive(Debug, Default)]
pub struct Splitter {
    buf: Vec<u8>,
}

impl Splitter {
    /// Bytes anhängen; liefert alle jetzt vollständigen Seiten.
    pub fn feed(&mut self, data: &[u8]) -> Vec<Page> {
        self.buf.extend_from_slice(data);
        let mut out = Vec::new();
        loop {
            // Anfang suchen
            match self.buf.windows(4).position(|w| w == b"OggS") {
                Some(0) => {}
                Some(k) => {
                    self.buf.drain(..k);
                }
                None => {
                    // höchstens „Ogg“ als Anfang behalten
                    let keep = self.buf.len().min(3);
                    self.buf.drain(..self.buf.len() - keep);
                    return out;
                }
            }
            if self.buf.len() < HEAD {
                return out;
            }
            let n = usize::from(self.buf[26]);
            if self.buf.len() < HEAD + n {
                return out;
            }
            let body: usize = self.buf[HEAD..HEAD + n]
                .iter()
                .map(|&b| usize::from(b))
                .sum();
            let len = HEAD + n + body;
            if self.buf.len() < len {
                return out;
            }
            out.push(Page(self.buf.drain(..len).collect()));
        }
    }
}

/// Merkt sich die Kopfseiten des laufenden logischen Stroms.
#[derive(Debug, Default, Clone)]
pub struct Headers {
    bytes: Vec<u8>,
    collecting: bool,
}

impl Headers {
    /// Seite ansehen; `true`, wenn sie zu den Kopfseiten gehört.
    pub fn observe(&mut self, p: &Page) -> bool {
        if p.bos() {
            self.bytes = p.0.clone();
            self.collecting = true;
            return true;
        }
        if self.collecting && p.granule() == 0 {
            self.bytes.extend_from_slice(&p.0);
            return true;
        }
        self.collecting = false;
        false
    }

    /// Kopfseiten (leer, solange keine gesehen wurden).
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Seite mit einem Paket (Länge < 255 · 255) ohne gültige Prüfsumme.
    pub(crate) fn page(bos: bool, granule: u64, seq: u32, body: &[u8]) -> Vec<u8> {
        let mut v = b"OggS\x00".to_vec();
        v.push(if bos { 2 } else { 0 });
        v.extend_from_slice(&granule.to_le_bytes());
        v.extend_from_slice(&7u32.to_le_bytes());
        v.extend_from_slice(&seq.to_le_bytes());
        v.extend_from_slice(&[0; 4]);
        let mut segs = vec![255u8; body.len() / 255];
        segs.push((body.len() % 255) as u8);
        v.push(segs.len() as u8);
        v.extend(segs);
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn pages_and_headers() {
        let id = page(true, 0, 0, b"kennung");
        let setup = page(false, 0, 1, &[1; 300]);
        let audio = page(false, 4096, 2, &[2; 100]);
        let mut stream = b"Rest".to_vec();
        for p in [&id, &setup, &audio] {
            stream.extend_from_slice(p);
        }
        let mut s = Splitter::default();
        let mut pages = Vec::new();
        for c in stream.chunks(7) {
            pages.extend(s.feed(c));
        }
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].0, id);
        assert_eq!(pages[2].0, audio);
        let mut h = Headers::default();
        let kinds: Vec<bool> = pages.iter().map(|p| h.observe(p)).collect();
        assert_eq!(kinds, [true, true, false]);
        assert_eq!(h.bytes(), [id.clone(), setup].concat());
        // spätere Seiten mit Granulposition 0 zählen nicht mehr
        assert!(!h.observe(&Page(page(false, 0, 3, b"x"))));
        assert_eq!(h.bytes().len(), id.len() + 300 + 29);
    }
}
