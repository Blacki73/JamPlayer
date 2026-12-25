//! ACS2 (Signatur `ACSP`, Anhang der Spec `skin-container-acs3-acs4.md`).

use super::{classify, ContainerFormat, LoadedSkin, Resource, Skin, SkinInfo};
use crate::bytes::Reader;
use crate::error::{Error, Result, Warning};
use crate::zlib::{inflate_zlib, max_inflated};

/// 8-Bit-Zeichenkette bis zum ersten Nullbyte; Bytes ≥ 0x80 werden als Latin-1 gedeutet
/// (Zeichensatz laut Spec [UNBESTÄTIGT], siehe `docs/cleanroom/rueckfragen.md`).
fn str8(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| char::from(b))
        .collect()
}

pub(super) fn read(data: &[u8], version: u8) -> Result<LoadedSkin> {
    let mut warnings = Vec::new();
    let mut h = Reader::new(data, "ACS2-Kopf");
    h.bytes(5)?;
    let names = h.bytes(0x48 - 5)?;
    let n = h.u32()?;
    let info = if version == 2 {
        Some(SkinInfo {
            name: str8(&names[..0x25 - 5]),
            author: str8(&names[0x25 - 5..]),
            description: String::new(),
            preview: None,
            meta: Vec::new(),
        })
    } else {
        None
    };
    let stream = h.rest();
    let (raw, used) = inflate_zlib(stream, max_inflated(stream.len()))
        .map_err(|e| Error::invalid("ACS2-Datenteil", e.to_string()))?;
    if used != stream.len() {
        warnings.push(Warning::new(
            None,
            format!(
                "{} überzählige Bytes nach dem zlib-Strom",
                stream.len() - used
            ),
        ));
    }
    let mut r = Reader::new(&raw, "ACS2-Einträge");
    // Kleinster Eintrag: Version 3 mit leerem Namen = 1 + 4 Bytes.
    if (n as usize) > r.remaining() / 5 {
        return Err(Error::invalid(
            "ACS2-Einträge",
            format!(
                "Eintragsanzahl N = {n} passt nicht in {} Bytes",
                r.remaining()
            ),
        ));
    }
    let mut resources = Vec::new();
    for idx in 0..n {
        let ctx = format!("Eintrag {idx}");
        let name = if version == 2 {
            str8(r.bytes(32).map_err(|e| e.within(&ctx))?)
        } else {
            let len = r.u8().map_err(|e| e.within(&ctx))? as usize;
            r.bytes(len)
                .map_err(|e| e.within(&ctx))?
                .iter()
                .map(|&b| char::from(b))
                .collect()
        };
        let ctx = format!("Eintrag {idx} „{name}“");
        let size = r.u32().map_err(|e| e.within(&ctx))? as usize;
        let data = r.bytes(size).map_err(|e| e.within(&ctx))?.to_vec();
        let kind = classify(&name, &data);
        resources.push(Resource { kind, name, data });
    }
    if !r.is_empty() {
        warnings.push(Warning::new(
            None,
            format!(
                "{} überzählige Bytes nach dem letzten Eintrag",
                r.remaining()
            ),
        ));
    }
    Ok(LoadedSkin {
        skin: Skin {
            format: ContainerFormat::Acs2 { version },
            compatibility_mode: Some(1),
            source_format: None,
            info,
            resources,
        },
        warnings,
    })
}
