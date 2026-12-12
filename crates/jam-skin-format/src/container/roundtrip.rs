//! Rundreise-Prüfung (Abnahme Phase 4, `docs/PLAN.md`): Skin lesen → als ACS5 schreiben →
//! wieder lesen → Inhalt vergleichen; zusätzlich ACS5 → ACS5 → ACS5.

use super::{read_skin, write_acs5, write_acs5_with_random_key, ContainerFormat, Skin, SkinInfo};
use crate::error::{Result, Warning};

/// Ergebnis von [`roundtrip`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundTripReport {
    /// Format der Quelldatei.
    pub source_format: ContainerFormat,
    /// Anzahl verglichener (nach ACS5 übernommener) Ressourcen.
    pub compared: usize,
    /// Beim Schreiben weggelassene Ressourcen (ohne ACS5-Typ); kein Fehler.
    pub omitted: Vec<Warning>,
    /// Abweichungen (leer = Rundreise bestanden).
    pub differences: Vec<String>,
}

impl RoundTripReport {
    /// `true`, wenn keine Abweichung gefunden wurde.
    pub fn is_ok(&self) -> bool {
        self.differences.is_empty()
    }
}

fn hex_pos(a: &[u8], b: &[u8]) -> String {
    match a.iter().zip(b).position(|(x, y)| x != y) {
        Some(i) => format!("erste Abweichung bei Byte {i}"),
        None => format!("Länge {} statt {}", b.len(), a.len()),
    }
}

/// Vergleicht den Inhalt zweier Skins (Info und Ressourcen, ohne das Containerformat).
/// `expected` sind die erwarteten Werte, `got` die wieder gelesenen.
pub fn compare_content(expected: &Skin, got: &Skin, what: &str, out: &mut Vec<String>) {
    let empty = SkinInfo::default();
    let ei = expected.info.as_ref().unwrap_or(&empty);
    let gi = got.info.as_ref().unwrap_or(&empty);
    if ei.name != gi.name {
        out.push(format!("{what}: Name „{}“ statt „{}“", gi.name, ei.name));
    }
    if ei.author != gi.author {
        out.push(format!(
            "{what}: Autor „{}“ statt „{}“",
            gi.author, ei.author
        ));
    }
    if ei.description != gi.description {
        out.push(format!("{what}: Beschreibung abweichend"));
    }
    match (&ei.preview, &gi.preview) {
        (None, None) => {}
        (Some(a), Some(b)) if a == b => {}
        (Some(a), Some(b)) => out.push(format!("{what}: Vorschau abweichend ({})", hex_pos(a, b))),
        (a, b) => out.push(format!(
            "{what}: Vorschau {} statt {}",
            if b.is_some() { "vorhanden" } else { "fehlt" },
            if a.is_some() { "vorhanden" } else { "keine" }
        )),
    }
    if expected.resources.len() != got.resources.len() {
        out.push(format!(
            "{what}: {} Ressourcen statt {}",
            got.resources.len(),
            expected.resources.len()
        ));
    }
    for (i, (e, g)) in expected.resources.iter().zip(&got.resources).enumerate() {
        if e.name != g.name {
            out.push(format!(
                "{what}: Ressource {i}: Name „{}“ statt „{}“",
                g.name, e.name
            ));
        }
        if e.kind != g.kind {
            out.push(format!(
                "{what}: Ressource {i} „{}“: Art {} statt {}",
                e.name,
                g.kind.label(),
                e.kind.label()
            ));
        }
        if e.data != g.data {
            out.push(format!(
                "{what}: Ressource {i} „{}“: Daten abweichend ({})",
                e.name,
                hex_pos(&e.data, &g.data)
            ));
        }
    }
}

/// Führt die Rundreise mit festem Schlüssel `key` aus.
///
/// 1. Quelle lesen (jedes Format), als ACS5 schreiben (Datei 2), wieder lesen und gegen die nach
///    Spec übernommenen Ressourcen der Quelle vergleichen (Metadaten, Anzahl, Namen, Arten, Daten).
///    Ressourcen ohne ACS5-Typ werden weggelassen und in [`RoundTripReport::omitted`] gemeldet.
/// 2. Datei 2 lesen und erneut schreiben (Datei 3): Inhalt gleich und – wegen des festen
///    Schlüssels – Bytes gleich; außerdem mit Zufallsschlüssel inhaltsgleich.
///
/// Ein `Err` bedeutet, dass die Quelle nicht lesbar ist; Abweichungen stehen im Bericht.
pub fn roundtrip(data: &[u8], key: &[u8]) -> Result<RoundTripReport> {
    let source = read_skin(data)?;
    let mut differences = Vec::new();

    let mut expected = source.skin.clone();
    expected.resources.retain(|r| r.kind.code().is_some());
    expected.format = ContainerFormat::Acs5;

    let file2 = write_acs5(&source.skin, key)?;
    let second = match read_skin(&file2.data) {
        Ok(s) => s,
        Err(e) => {
            differences.push(format!("ACS5 (Datei 2) nicht lesbar: {e}"));
            return Ok(RoundTripReport {
                source_format: source.skin.format,
                compared: expected.resources.len(),
                omitted: file2.warnings,
                differences,
            });
        }
    };
    // Warnungen beim Lesen von Datei 2 (z. B. unbekannte Typen) sind kein Fehler; maßgeblich ist
    // der Inhalt.
    compare_content(&expected, &second.skin, "Quelle → ACS5", &mut differences);

    let file3 = write_acs5(&second.skin, key)?;
    if !file3.warnings.is_empty() {
        differences.push("Datei 3: Ressourcen weggelassen".into());
    }
    match read_skin(&file3.data) {
        Ok(third) => compare_content(&second.skin, &third.skin, "ACS5 → ACS5", &mut differences),
        Err(e) => differences.push(format!("ACS5 (Datei 3) nicht lesbar: {e}")),
    }
    if file2.data != file3.data {
        differences.push(format!(
            "ACS5 → ACS5 mit festem Schlüssel nicht bytegleich ({})",
            hex_pos(&file2.data, &file3.data)
        ));
    }
    let random = write_acs5_with_random_key(&second.skin)?;
    match read_skin(&random.data) {
        Ok(r) => compare_content(
            &second.skin,
            &r.skin,
            "ACS5 → ACS5 (Zufallsschlüssel)",
            &mut differences,
        ),
        Err(e) => differences.push(format!("ACS5 mit Zufallsschlüssel nicht lesbar: {e}")),
    }

    Ok(RoundTripReport {
        source_format: source.skin.format,
        compared: expected.resources.len(),
        omitted: file2.warnings,
        differences,
    })
}
