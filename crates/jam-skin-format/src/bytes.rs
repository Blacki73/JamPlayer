//! Geprüftes Lesen und Schreiben von Little-Endian-Feldern.

use crate::error::{Error, Result};

/// Lesezeiger über einem Byte-Slice; jede Operation prüft die Restlänge.
#[derive(Debug, Clone)]
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    context: &'static str,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8], context: &'static str) -> Self {
        Reader {
            data,
            pos: 0,
            context,
        }
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    pub(crate) fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    pub(crate) fn rest(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    pub(crate) fn eof(&self, needed: usize) -> Error {
        Error::UnexpectedEof {
            context: self.context.to_owned(),
            offset: self.pos,
            needed,
        }
    }

    pub(crate) fn invalid(&self, message: impl Into<String>) -> Error {
        Error::invalid(format!("{} (Offset {})", self.context, self.pos), message)
    }

    pub(crate) fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.remaining() {
            return Err(self.eof(n));
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let s = self.bytes(N)?;
        let mut a = [0u8; N];
        a.copy_from_slice(s);
        Ok(a)
    }

    pub(crate) fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub(crate) fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    /// `n` UTF-16LE-Codeeinheiten als Rohwerte.
    pub(crate) fn utf16_units(&mut self, n: usize) -> Result<Vec<u16>> {
        let len = n.checked_mul(2).ok_or_else(|| self.eof(usize::MAX))?;
        let raw = self.bytes(len)?;
        Ok(raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect())
    }

    /// `n` UTF-16LE-Codeeinheiten als Zeichenkette (ungültige Surrogate sind ein Fehler).
    pub(crate) fn utf16(&mut self, n: usize) -> Result<String> {
        let start = self.pos;
        let units = self.utf16_units(n)?;
        String::from_utf16(&units).map_err(|_| {
            Error::invalid(
                format!("{} (Offset {start})", self.context),
                "ungültiges UTF-16",
            )
        })
    }

    /// `str16`: `u16 n` + n UTF-16LE-Codeeinheiten.
    pub(crate) fn str16(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        self.utf16(n)
    }

    /// `str16`, ungültige Surrogate werden ersetzt; zweiter Wert = Ersetzung war nötig.
    pub(crate) fn str16_lossy(&mut self) -> Result<(String, bool)> {
        let n = self.u16()? as usize;
        let units = self.utf16_units(n)?;
        match String::from_utf16(&units) {
            Ok(s) => Ok((s, false)),
            Err(_) => Ok((String::from_utf16_lossy(&units), true)),
        }
    }
}

/// Schreibhilfen für Little-Endian-Felder.
pub(crate) trait WriteLe {
    fn put_u8(&mut self, v: u8);
    fn put_u16(&mut self, v: u16);
    fn put_u32(&mut self, v: u32);
    fn put_i32(&mut self, v: i32);
    fn put_utf16(&mut self, s: &str);
}

impl WriteLe for Vec<u8> {
    fn put_u8(&mut self, v: u8) {
        self.push(v);
    }
    fn put_u16(&mut self, v: u16) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn put_u32(&mut self, v: u32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn put_i32(&mut self, v: i32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn put_utf16(&mut self, s: &str) {
        for u in s.encode_utf16() {
            self.put_u16(u);
        }
    }
}

/// Anzahl der UTF-16-Codeeinheiten einer Zeichenkette.
pub(crate) fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Schreibt `str16`; Fehler, wenn die Zeichenkette mehr als 65535 Codeeinheiten hat.
pub(crate) fn put_str16(out: &mut Vec<u8>, s: &str, context: &str) -> Result<()> {
    let n = utf16_len(s);
    let n16 = u16::try_from(n).map_err(|_| {
        Error::invalid(
            context,
            format!("Zeichenkette zu lang ({n} UTF-16-Einheiten, höchstens 65535)"),
        )
    })?;
    out.put_u16(n16);
    out.put_utf16(s);
    Ok(())
}

/// Wandelt eine Länge in `u32` um (Fehler bei Überlauf).
pub(crate) fn len_u32(n: usize, context: &str) -> Result<u32> {
    u32::try_from(n).map_err(|_| Error::invalid(context, format!("Länge {n} passt nicht in u32")))
}
