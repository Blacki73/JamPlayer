//! ACS5 (Spec `skin-container-acs5.md`).

use super::jamps::{meta_from_text, meta_to_text, JAMPS_SIGNATURE, JAMPS_VERSION, META_FORMAT};
use super::{parse_info, ContainerFormat, LoadedSkin, Resource, ResourceKind, Skin, SkinInfo};
use crate::bytes::{len_u32, put_str16, Reader, WriteLe};
use crate::error::{Error, Result, Warning};
use crate::zlib::{deflate_zlib, inflate_zlib_sized, InflateError};

/// Schlüssellänge, die der Schreiber verwendet (Spec ACS5 §6).
pub const ACS5_KEY_LEN: usize = 16;

pub(super) fn read(data: &[u8]) -> Result<LoadedSkin> {
    read_container(data, false)
}

/// J1: `.jamps` lesen (Signatur `JAMS`, Info-Block mit Metadatenfeld).
pub(super) fn read_jamps(data: &[u8]) -> Result<LoadedSkin> {
    read_container(data, true)
}

/// Info-Block von `.jamps`: wie ACS5, nach der Beschreibung ein weiteres `str16` mit den
/// Metadaten (`Schlüssel=Wert`, CR LF) [Festlegung JamPlayer, Rückfrage 516].
fn parse_jamps_info(block: &[u8]) -> Result<SkinInfo> {
    let mut r = Reader::new(block, "Info-Block");
    let name = r.str16()?;
    let author = r.str16()?;
    let description = r.str16()?;
    let meta = meta_from_text(&r.str16()?);
    let preview = if r.is_empty() {
        None
    } else {
        match r.u8()? {
            0 => None,
            _ => Some(r.rest().to_vec()),
        }
    };
    Ok(SkinInfo {
        name,
        author,
        description,
        preview,
        meta,
    })
}

fn read_container(data: &[u8], jams: bool) -> Result<LoadedSkin> {
    let mut warnings = Vec::new();
    let what = if jams { "JAMPS-Kopf" } else { "ACS5-Kopf" };
    let mut h = Reader::new(data, what);
    let sig = h.bytes(4)?;
    let want: &[u8] = if jams { JAMPS_SIGNATURE } else { b"ACS5" };
    if sig != want {
        return Err(Error::Unsupported(format!("keine {what}-Signatur")));
    }
    let b4 = h.u8()?;
    let ver = h.u32()?;
    let b9 = h.u8()?;
    let k = h.u8()? as usize;
    // .jamps: jede Formatversion ≥ 1 wird gelesen; über die Erweiterungen entscheidet
    // `jamps::check_extensions` (§2)
    let odd_version = if jams { ver == 0 } else { ver != 500 };
    if b4 != 0 || odd_version || b9 != 0 {
        warnings.push(Warning::new(
            None,
            format!("ungewöhnliche Kopfwerte: Byte 4 = {b4}, Version = {ver}, Byte 9 = {b9}"),
        ));
    }
    if k == 0 {
        return Err(Error::invalid(what, "Schlüssellänge K = 0"));
    }
    let key = h.bytes(k)?;
    let start = h.pos();

    // Entschlüsseln: Schlüsselindex = absolute Dateiposition mod K.
    let plain: Vec<u8> = data[start..]
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ key[(start + i) % k])
        .collect();

    let mut r = Reader::new(&plain, "ACS5-Nutzdaten");
    let l = r.u32()? as usize;
    let block = r
        .bytes(l)
        .map_err(|e| e.within("Info-Block (Länge L über Dateiende)"))?;
    let info = if jams {
        parse_jamps_info(block)?
    } else {
        parse_info(block)?
    };
    let n = r.u32()?;
    // Jede Ressource belegt mindestens 2 + 1 + 4 + 1 = 8 Bytes.
    if (n as usize) > r.remaining() / 8 {
        return Err(Error::invalid(
            "ACS5-Nutzdaten",
            format!(
                "Ressourcenanzahl N = {n} passt nicht in die restlichen {} Bytes",
                r.remaining()
            ),
        ));
    }
    let mut resources = Vec::new();
    for idx in 0..n {
        let ctx = |name: Option<&str>| match name {
            Some(nm) => format!("Ressource {idx} „{nm}“"),
            None => format!("Ressource {idx}"),
        };
        let (name, lossy) = r.str16_lossy().map_err(|e| e.within(&ctx(None)))?;
        if lossy {
            warnings.push(Warning::new(
                Some(&name),
                "Name enthält ungültiges UTF-16 (ersetzt)",
            ));
        }
        let c = ctx(Some(&name));
        let ty = r.u8().map_err(|e| e.within(&c))?;
        let u = r.u32().map_err(|e| e.within(&c))? as usize;
        let z = r.u8().map_err(|e| e.within(&c))?;
        let data = match z {
            0 => r.bytes(u).map_err(|e| e.within(&c))?.to_vec(),
            1 => {
                let cl = r.u32().map_err(|e| e.within(&c))? as usize;
                let stream = r.bytes(cl).map_err(|e| e.within(&c))?;
                match inflate_zlib_sized(stream, u) {
                    Ok((d, used)) if d.len() == u => {
                        if used != stream.len() {
                            warnings.push(Warning::new(
                                Some(&name),
                                format!(
                                    "{} überzählige Bytes nach dem zlib-Strom",
                                    stream.len() - used
                                ),
                            ));
                        }
                        d
                    }
                    Ok((d, _)) => {
                        warnings.push(Warning::new(
                            Some(&name),
                            format!(
                                "Entpackgröße {} statt U = {u}, Ressource übersprungen",
                                d.len()
                            ),
                        ));
                        continue;
                    }
                    Err(e) => {
                        let msg = match e {
                            InflateError::TooLarge => {
                                format!("entpackt größer als U = {u}, Ressource übersprungen")
                            }
                            e => format!("{e}, Ressource übersprungen"),
                        };
                        warnings.push(Warning::new(Some(&name), msg));
                        continue;
                    }
                }
            }
            other => {
                return Err(Error::invalid(
                    c,
                    format!("unbekanntes Kompressionskennzeichen Z = {other}"),
                ))
            }
        };
        let kind = ResourceKind::from_code(ty);
        if matches!(kind, ResourceKind::Unknown(_)) {
            warnings.push(Warning::new(
                Some(&name),
                format!("unbekannter Ressourcentyp {ty} (Rohdaten erhalten)"),
            ));
        }
        resources.push(Resource { kind, name, data });
    }
    if !r.is_empty() {
        warnings.push(Warning::new(
            None,
            format!("{} überzählige Bytes am Dateiende", r.remaining()),
        ));
    }
    Ok(LoadedSkin {
        skin: Skin {
            format: if jams {
                ContainerFormat::Jamps { version: ver }
            } else {
                ContainerFormat::Acs5
            },
            compatibility_mode: super::schema_compatibility_mode(&resources),
            source_format: None,
            info: Some(info),
            resources,
        },
        warnings,
    })
}

/// Schreibt einen Skin als ACS5 mit dem gegebenen Schlüssel (Länge 1–255; Spec empfiehlt 16).
///
/// Typ 1 (Bild) wird unkomprimiert, alle anderen Typen zlib-komprimiert gespeichert
/// (beobachtete Kombination, Spec §6). Ressourcen ohne ACS5-Typ ([`ResourceKind::Unclassified`],
/// z. B. `.ini`/`.txt`/`.bmp` aus älteren Containern) werden mit Warnung weggelassen
/// (Spec `skin-container-acs3-acs4.md` §6, v1.1). Fehlt der Info-Block, wird ein leerer ohne
/// Vorschau geschrieben.
pub fn write_acs5(skin: &Skin, key: &[u8]) -> Result<Acs5Output> {
    write_container(skin, key, false)
}

/// J1: Schreibt einen Skin als `.jamps` (Signatur `JAMS`, Version [`JAMPS_VERSION`], Metadaten
/// im Info-Block; `JamFormat` wird gesetzt). Sonst wie [`write_acs5`]. Erweiterungen bleiben
/// erhalten; für ACS5 vorher `jamps::strip_for_acs5`.
pub fn write_jamps(skin: &Skin, key: &[u8]) -> Result<Acs5Output> {
    write_container(skin, key, true)
}

fn write_container(skin: &Skin, key: &[u8], jams: bool) -> Result<Acs5Output> {
    let k = u8::try_from(key.len())
        .ok()
        .filter(|&k| k > 0)
        .ok_or_else(|| Error::invalid("ACS5 schreiben", "Schlüssellänge muss 1–255 sein"))?;

    let mut payload = Vec::new();
    let empty = SkinInfo::default();
    let info = skin.info.as_ref().unwrap_or(&empty);
    let mut block = Vec::new();
    put_str16(&mut block, &info.name, "Name des Skins")?;
    put_str16(&mut block, &info.author, "Autor")?;
    put_str16(&mut block, &info.description, "Beschreibung")?;
    if jams {
        let mut meta = info.meta.clone();
        if !meta
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case(META_FORMAT))
        {
            meta.insert(0, (META_FORMAT.to_owned(), JAMPS_VERSION.to_string()));
        }
        put_str16(&mut block, &meta_to_text(&meta), "Metadaten")?;
    }
    match &info.preview {
        Some(bmp) => {
            block.put_u8(1);
            block.extend_from_slice(bmp);
        }
        None => block.put_u8(0),
    }
    payload.put_u32(len_u32(block.len(), "Info-Block")?);
    payload.extend_from_slice(&block);
    let mut warnings = Vec::new();
    let mut written = Vec::new();
    for res in &skin.resources {
        match res.kind.code() {
            Some(ty) => written.push((ty, res)),
            None => warnings.push(Warning::new(
                Some(&res.name),
                "kein ACS5-Typ, beim Schreiben weggelassen",
            )),
        }
    }
    payload.put_u32(len_u32(written.len(), "Ressourcenanzahl")?);
    for (ty, res) in written {
        let ctx = format!("Ressource „{}“", res.name);
        put_str16(&mut payload, &res.name, &ctx)?;
        payload.put_u8(ty);
        payload.put_u32(len_u32(res.data.len(), &ctx)?);
        if res.kind == ResourceKind::Image {
            payload.put_u8(0);
            payload.extend_from_slice(&res.data);
        } else {
            payload.put_u8(1);
            let z = deflate_zlib(&res.data);
            payload.put_u32(len_u32(z.len(), &ctx)?);
            payload.extend_from_slice(&z);
        }
    }

    let mut out = Vec::with_capacity(11 + key.len() + payload.len());
    if jams {
        out.extend_from_slice(JAMPS_SIGNATURE);
        out.put_u8(0);
        out.put_u32(JAMPS_VERSION);
    } else {
        out.extend_from_slice(b"ACS5");
        out.put_u8(0);
        out.put_u32(500);
    }
    out.put_u8(0);
    out.put_u8(k);
    out.extend_from_slice(key);
    let start = out.len();
    let kl = key.len();
    out.extend(
        payload
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ key[(start + i) % kl]),
    );
    Ok(Acs5Output {
        data: out,
        warnings,
    })
}

/// Ergebnis von [`write_acs5`]: Dateiinhalt und Warnungen (weggelassene Ressourcen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acs5Output {
    /// Inhalt der ACS5-Datei.
    pub data: Vec<u8>,
    /// Weggelassene Ressourcen u. Ä.
    pub warnings: Vec<Warning>,
}

/// Schreibt einen Skin als ACS5 mit einem zufälligen 16-Byte-Schlüssel ([`random_key`]).
pub fn write_acs5_with_random_key(skin: &Skin) -> Result<Acs5Output> {
    write_acs5(skin, &random_key())
}

/// Erzeugt einen zufälligen 16-Byte-Schlüssel.
///
/// Der Schlüssel dient nur der Verschleierung (kein kryptografischer Zweck). Quelle: Systemzeit,
/// Prozess-ID, Zähler und die zufällige Initialisierung der Standard-Hashtabelle, gemischt mit
/// SplitMix64.
pub fn random_key() -> [u8; ACS5_KEY_LEN] {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let mut h = RandomState::new().build_hasher();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    h.write_u128(nanos);
    h.write_u32(std::process::id());
    h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    let mut state = h.finish();
    let mut key = [0u8; ACS5_KEY_LEN];
    for chunk in key.chunks_mut(8) {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
    }
    key
}
