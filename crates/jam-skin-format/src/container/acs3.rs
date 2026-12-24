//! ACS3 (Varianten A und B) und ACS4 (Spec `skin-container-acs3-acs4.md`).

use std::collections::HashSet;

use super::{classify, parse_info, ContainerFormat, LoadedSkin, Resource, Skin};
use crate::bytes::Reader;
use crate::error::{Error, Result, Warning};
use crate::zlib::{inflate_zlib, inflate_zlib_sized, max_inflated, InflateError};

const MAGIC: u32 = 0x4143_5333;

pub(super) fn read(data: &[u8], format: ContainerFormat) -> Result<LoadedSkin> {
    let mut warnings = Vec::new();
    let mut h = Reader::new(data, "Dateikopf");
    h.bytes(5)?; // Signatur + V, bereits über detect_format geprüft
    let (w, l, start) = match format {
        ContainerFormat::Acs3A => (h.u32()?, None, 9usize),
        _ => {
            let version = h.u32()?;
            let expected = if format == ContainerFormat::Acs4 {
                450
            } else {
                0x0001_015E
            };
            if version != expected {
                warnings.push(Warning::new(
                    None,
                    format!("ungewöhnlicher Versionswert {version:#X} im Kopf"),
                ));
            }
            let w = h.u32()?;
            let l = h.u32()? as usize;
            (w, Some(l), 17usize)
        }
    };
    let key = (w ^ MAGIC).to_le_bytes();

    // Entschleiern: nur die ersten R4 Bytes, die letzten R mod 4 bleiben unverändert.
    let raw = &data[start..];
    let r4 = raw.len() - raw.len() % 4;
    let mut plain: Vec<u8> = raw
        .iter()
        .enumerate()
        .map(|(i, &b)| if i < r4 { b ^ key[i % 4] } else { b })
        .collect();

    let mut info = None;
    let mut data_start = 0usize;
    if let Some(l) = l {
        if l > plain.len() {
            return Err(Error::invalid(
                "Info-Block",
                format!(
                    "Länge L = {l} über Dateiende ({} Bytes Nutzdaten)",
                    plain.len()
                ),
            ));
        }
        info = Some(parse_info(&plain[..l])?);
        data_start = l;
    }

    let mut expected_size = None;
    if format == ContainerFormat::Acs4 {
        // Größenfeld U steht unverschleiert in der Datei.
        let u_raw = raw
            .get(data_start..data_start + 4)
            .ok_or_else(|| Error::UnexpectedEof {
                context: "ACS4-Größenfeld".into(),
                offset: start + data_start,
                needed: 4,
            })?;
        plain[data_start..data_start + 4].copy_from_slice(u_raw);
        expected_size = Some(u32::from_le_bytes([u_raw[0], u_raw[1], u_raw[2], u_raw[3]]) as usize);
        data_start += 4;
    }

    let stream = &plain[data_start..];
    let limit = expected_size.unwrap_or_else(|| max_inflated(stream.len()));
    let inflated = match expected_size {
        Some(u) => inflate_zlib_sized(stream, u),
        None => inflate_zlib(stream, limit),
    };
    let (archive, used) = inflated.map_err(|e| match e {
        InflateError::TooLarge => Error::invalid(
            "Datenteil",
            format!("Archiv größer als angegebene Größe U = {limit}"),
        ),
        e => Error::invalid("Datenteil", e.to_string()),
    })?;
    if let Some(u) = expected_size {
        if archive.len() != u {
            return Err(Error::invalid(
                "Datenteil",
                format!("Archivgröße {} statt U = {u}", archive.len()),
            ));
        }
    }
    if used != stream.len() {
        warnings.push(Warning::new(
            None,
            format!(
                "{} überzählige Bytes nach dem zlib-Strom",
                stream.len() - used
            ),
        ));
    }

    let resources = parse_archive(&archive, &mut warnings)?;
    Ok(LoadedSkin {
        skin: Skin {
            format,
            compatibility_mode: super::compatibility_mode_of(format),
            source_format: None,
            info,
            resources,
        },
        warnings,
    })
}

/// Archiv mit Inhaltsverzeichnis (Spec §6).
fn parse_archive(archive: &[u8], warnings: &mut Vec<Warning>) -> Result<Vec<Resource>> {
    let mut r = Reader::new(archive, "Inhaltsverzeichnis");
    let n = r.u32()?;
    // Jeder Eintrag belegt mindestens 2 + 4 + 4 = 10 Bytes.
    if (n as usize) > r.remaining() / 10 {
        return Err(Error::invalid(
            "Inhaltsverzeichnis",
            format!(
                "Eintragsanzahl N = {n} passt nicht in die restlichen {} Bytes",
                r.remaining()
            ),
        ));
    }
    let mut entries = Vec::new();
    for idx in 0..n {
        let (name, lossy) = r
            .str16_lossy()
            .map_err(|e| e.within(&format!("Eintrag {idx}")))?;
        if lossy {
            warnings.push(Warning::new(
                Some(&name),
                "Name enthält ungültiges UTF-16 (ersetzt)",
            ));
        }
        let ctx = format!("Eintrag {idx} „{name}“");
        let off = r.u32().map_err(|e| e.within(&ctx))? as usize;
        let size = r.u32().map_err(|e| e.within(&ctx))? as usize;
        entries.push((name, off, size));
    }
    let area = r.rest();
    let mut seen = HashSet::new();
    let mut resources = Vec::new();
    let mut max_end = 0usize;
    for (idx, (name, off, size)) in entries.into_iter().enumerate() {
        let end = off.checked_add(size).filter(|&e| e <= area.len());
        let Some(end) = end else {
            warnings.push(Warning::new(
                Some(&name),
                format!(
                    "Eintrag {idx}: Bereich {off}+{size} über das Ende des Datenbereichs \
                     ({} Bytes), übersprungen",
                    area.len()
                ),
            ));
            continue;
        };
        max_end = max_end.max(end);
        // Namen werden ohne Beachtung der Groß-/Kleinschreibung verglichen (Spec §6, v1.1).
        if !seen.insert(name.to_lowercase()) {
            warnings.push(Warning::new(
                Some(&name),
                "doppelter Name (ohne Groß-/Kleinschreibung), erster Eintrag wird verwendet",
            ));
            continue;
        }
        let data = area[off..end].to_vec();
        let kind = classify(&name, &data);
        resources.push(Resource { kind, name, data });
    }
    if max_end < area.len() {
        warnings.push(Warning::new(
            None,
            format!(
                "{} unbenutzte Bytes am Ende des Datenbereichs",
                area.len() - max_end
            ),
        ));
    }
    Ok(resources)
}
