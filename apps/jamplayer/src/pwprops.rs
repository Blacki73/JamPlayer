//! S11 (BUG-068): Name, Symbol und Medienrolle des Wiedergabestroms in PipeWire.
//!
//! Die Ausgabe läuft über ALSA; mit PipeWire übernimmt das ALSA-Modul `pipewire` den Strom und
//! nennt ihn sonst „PipeWire ALSA [jamplayer]“. Das Modul liest beim Öffnen zusätzliche
//! Knoteneigenschaften aus der Umgebungsvariable `PIPEWIRE_ALSA` (Text im Format der
//! PipeWire-Eigenschaften, `{ schlüssel = "wert" … }`). Der eigene Prozess kann die Umgebung
//! ohne `unsafe` nicht ändern (`std::env::set_var`); deshalb startet sich der Player beim
//! Programmstart einmal selbst neu (`exec`, gleiche PID, gleiche Argumente) mit gesetzter
//! Variable (Rückfrage 510). Das wirkt bei jedem Start (Paket, AppImage, Terminal), auch ohne
//! Startskript. Ist `PIPEWIRE_ALSA` schon gesetzt (vom Benutzer oder nach dem Neustart), bleibt
//! sie unverändert. Ohne PipeWire beachtet niemand die Variable; schlägt der Neustart fehl, läuft
//! der Player ohne sie weiter.

use std::ffi::OsString;

/// Name der Umgebungsvariable des ALSA-Moduls `pipewire`.
pub const ENV: &str = "PIPEWIRE_ALSA";

/// Anzeigename des Stroms (Wunsch des Projektinhabers).
pub const DISPLAY_NAME: &str = "JAM|Player";

/// Knoteneigenschaften für `PIPEWIRE_ALSA`: Anzeigename, Programmname und -kennung, Symbol
/// (App-ID, wie die Desktop-Datei), Medienrolle Musik.
pub fn properties(app_id: &str) -> String {
    format!(
        "{{ application.name = \"{DISPLAY_NAME}\" node.description = \"{DISPLAY_NAME}\" \
         media.name = \"{DISPLAY_NAME}\" application.id = \"{app_id}\" \
         application.icon-name = \"{app_id}\" media.role = \"Music\" }}"
    )
}

/// Ist ein Neustart mit gesetzter Variable nötig? Nur, wenn sie noch fehlt.
pub fn needs_restart(current: Option<&OsString>) -> bool {
    current.is_none()
}

/// Beim Programmstart aufrufen (vor allen Fäden): einmal mit `PIPEWIRE_ALSA` neu starten.
/// Kehrt nur zurück, wenn kein Neustart nötig ist oder er fehlschlägt.
pub fn restart_with_properties(app_id: &str) {
    use std::os::unix::process::CommandExt;
    if !needs_restart(std::env::var_os(ENV).as_ref()) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut args = std::env::args_os();
    let arg0 = args.next().unwrap_or_else(|| exe.clone().into_os_string());
    let err = std::process::Command::new(&exe)
        .arg0(arg0)
        .args(args)
        .env(ENV, properties(app_id))
        .exec();
    // nur bei einem Fehler zurück: ohne die Eigenschaften weiter
    eprintln!("Hinweis: PipeWire-Name nicht gesetzt ({err})");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eigenschaften: Anzeigename, Symbol, Rolle; Neustart nur ohne gesetzte Variable.
    #[test]
    fn properties_and_restart_rule() {
        let p = properties("io.github.blacki73.JamPlayer");
        assert!(p.starts_with('{') && p.ends_with('}'));
        for want in [
            "application.name = \"JAM|Player\"",
            "node.description = \"JAM|Player\"",
            "application.icon-name = \"io.github.blacki73.JamPlayer\"",
            "media.role = \"Music\"",
        ] {
            assert!(p.contains(want), "{p}");
        }
        assert!(needs_restart(None));
        assert!(!needs_restart(Some(&OsString::from("{ }"))));
    }
}
