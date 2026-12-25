//! Cleanroom-Leser/-Schreiber für Skin-Container und ihre Ressourcen.
//!
//! Einzige Formatquelle sind die Specs unter `docs/spec/` (Cleanroom-Prozess,
//! `docs/cleanroom/PROCESS.md`). Module:
//!
//! - [`container`]: ACS5, ACS4, ACS3 (Varianten A/B), ACS2, `.jamps` lesen → [`Skin`]; ACS5 und
//!   `.jamps` schreiben ([`container::jamps`]: Erweiterungen, Export nach ACS5).
//! - [`image`]: `ACLIMG32`, `ASEIMG32`, `MySknImg` → [`image::SkinImage`]; Einzelbilder,
//!   9-Slice, Umwandlung und Schreiben als `ACLIMG32`; BMP-Vorschau.
//! - [`xml`]: Text-XML, `BXML`, `SXML` → [`xml::Element`]; Schreiben SXML/Text-XML; `imageSet`.
//! - [`migrate`]: Umwandlung alter Skins (ACS3 A/B, ACS4) in das ACS5-Modell; [`legacy`]: Stufe 1.
//! - [`script`]: `FSXMLBIN` lesen/schreiben, typisierter Syntaxbaum mit Ausdrucksbäumen.
//!
//! Alle Leser sind gegen fehlerhafte Eingaben abgesichert: keine Panik, keine großen
//! Vorab-Allokationen aus ungeprüften Längenfeldern, begrenzte Verschachtelungstiefe.
//!
//! ```
//! use jam_skin_format::{read_skin, write_acs5, Resource, ResourceKind, Skin, SkinInfo};
//!
//! let mut skin = Skin::new(Some(SkinInfo { name: "Demo".into(), ..SkinInfo::default() }));
//! skin.resources.push(Resource {
//!     kind: ResourceKind::Language,
//!     name: "Deutsch".into(),
//!     data: vec![0xFF, 0xFE, b'[', 0],
//! });
//! let bytes = write_acs5(&skin, &[7u8; 16]).unwrap().data;
//! let loaded = read_skin(&bytes).unwrap();
//! assert_eq!(loaded.skin, skin);
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod addon;
mod bytes;
pub mod container;
mod error;
pub mod image;
pub mod legacy;
pub mod migrate;
pub mod script;
pub mod xml;
mod zlib;

pub use container::fold_ci;
pub use container::jamps;
pub use container::{
    classify, compatibility_mode_of, detect_format, random_key, read_skin, roundtrip, sniff,
    strip_extension, write_acs5, write_acs5_with_random_key, write_jamps, Acs5Output,
    ContainerFormat, DataFormat, LoadedSkin, Resource, ResourceIndex, ResourceKind,
    RoundTripReport, Skin, SkinInfo,
};
pub use error::{Error, Result, Warning};

/// H2: größte entpackte Größe eines zlib-Stroms (Ressource, Archiv, Bilddaten): 256 MiB.
/// Schützt vor Entpack-Bomben (Deflate erreicht etwa 1000:1); echte Skins liegen weit darunter.
pub const MAX_UNPACKED: usize = 256 << 20;

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
