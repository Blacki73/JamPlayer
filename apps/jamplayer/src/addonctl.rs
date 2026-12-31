//! Skins aus Add-on-Paketen installieren (H5c, `docs/spec/addon-package.md` v0.1).
//!
//! - Wege: Menü „Skins“ → „Skin installieren …“ (Dateiauswahl) und Ziehen einer
//!   `.aimppack`/`.zip` auf das Fenster.
//! - Genau eine `.acs5`/`.acs4` im Wurzelverzeichnis → in den Skin-Ordner
//!   (H5d: `$XDG_CONFIG_HOME/jamplayer/skins`, [`crate::start::skins_dir`]) kopieren, danach Angebot
//!   „Anwenden“; `.acs3`/`.acs2` ebenso mit Hinweis auf eingeschränkte Unterstützung.
//! - Plugin-, Kodierer- und Symbolsatz-Pakete: Meldung, nichts installiert; sonst „Kein gültiges
//!   Add-on-Paket“. Unsichere Pfade lehnen das Paket ab (`jam_skin_format::addon`).
//! - Gibt es die Datei schon, fragt das Meldungsfenster vor dem Ersetzen.

use std::path::{Path, PathBuf};

use jam_skin_format::addon::{self, Addon, AddonError};

use super::schedctl::MsgPurpose;
use super::FormWindow;
use crate::i18n::{tr, trf};
use crate::msgwin::MsgPane;

/// Endungen von Add-on-Paketen.
pub const ADDON_EXTENSIONS: &[&str] = &["aimppack", "zip"];

/// J1: Endungen für „Skin installieren …“: Skin-Dateien und Add-on-Pakete.
pub const INSTALL_EXTENSIONS: [&str; 6] = ["jamps", "acs5", "acs4", "acs3", "aimppack", "zip"];

fn has_ext(p: &Path, list: &[&str]) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.contains(&e.to_ascii_lowercase().as_str()))
}

/// Ist `p` ein Add-on-Paket (nach der Endung)?
pub fn is_addon(p: &Path) -> bool {
    has_ext(p, ADDON_EXTENSIONS)
}

/// J1: Ist `p` eine Skin-Datei (`.jamps`, `.acs5`, `.acs4`, `.acs3`)?
pub fn is_skin_file(p: &Path) -> bool {
    has_ext(p, crate::start::SKIN_EXTENSIONS)
}

/// Lässt sich `p` als Skin installieren (Paket oder Skin-Datei)?
pub fn is_installable(p: &Path) -> bool {
    is_addon(p) || is_skin_file(p)
}

/// J1: Skin-Datei `src` in den Ordner `dir` kopieren (gleicher Dateiname; liegt sie schon
/// dort, bleibt sie). Vorher wird sie gelesen: Fehler (z. B. „braucht eine neuere
/// JamPlayer-Version“) als Text. Liefert den Zielpfad.
pub fn copy_skin_into(src: &Path, dir: &Path) -> Result<PathBuf, String> {
    let data = read_package(src)?;
    jam_skin_format::read_skin(&data).map_err(|e| e.to_string())?;
    let name = src
        .file_name()
        .ok_or_else(|| tr("addon.invalid").to_owned())?;
    let to = dir.join(name);
    let same = |a: &Path, b: &Path| {
        std::fs::canonicalize(a).ok().is_some()
            && std::fs::canonicalize(a).ok() == std::fs::canonicalize(b).ok()
    };
    if same(src, &to) {
        return Ok(to);
    }
    std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&to, &data))
        .map_err(|e| {
            trf(
                "addon.write_failed",
                &[("name", &name.to_string_lossy()), ("error", &e.to_string())],
            )
        })?;
    Ok(to)
}

/// Wartende Entscheidung nach dem Installieren.
#[derive(Debug, Clone, PartialEq)]
pub enum AddonPending {
    /// Datei gibt es schon: Ziel, Inhalt, eingeschränkt unterstützt
    Replace(PathBuf, Vec<u8>, bool),
    /// installiert: anwenden?
    Apply(PathBuf),
}

impl FormWindow {
    /// Skin-Ordner für Installationen: der des Fensters, sonst der Vorgabeordner.
    fn install_dir(&self) -> Option<PathBuf> {
        self.skins_dir.clone().or_else(crate::start::skins_dir)
    }

    /// Paket `path` installieren (Meldungen im Meldungsfenster). Liefert, ob sich etwas
    /// änderte (Meldung offen).
    pub fn install_addon(&mut self, path: &Path) -> bool {
        let title = tr("addon.title");
        let data = match read_package(path) {
            Ok(d) => d,
            Err(e) => {
                self.notice(title, &e);
                return true;
            }
        };
        // J1: Skin-Datei direkt (nach der Signatur geprüft; Fehler wie „neuere Version“ melden)
        let parsed = if is_skin_file(path) && !is_addon(path) {
            match jam_skin_format::read_skin(&data) {
                Ok(l) => Ok(Addon::Skin {
                    name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    // Formatgrenze (`skin-kompatibilitaet.md` §1): nur der Hinweis beim
                    // Installieren (ACS2/ACS3 mit eingeschränkter Darstellung), keine Regel
                    limited: matches!(
                        l.skin.format,
                        jam_skin_format::ContainerFormat::Acs3A
                            | jam_skin_format::ContainerFormat::Acs3B
                            | jam_skin_format::ContainerFormat::Acs2 { .. }
                    ),
                    data,
                }),
                Err(e) => {
                    self.notice(title, &e.to_string());
                    return true;
                }
            }
        } else {
            addon::inspect(&data)
        };
        match parsed {
            Ok(Addon::Skin {
                name,
                data,
                limited,
            }) => {
                let Some(dir) = self.install_dir() else {
                    self.notice(title, tr("addon.no_dir"));
                    return true;
                };
                // nur der Dateiname (die Prüfung lässt keine Ordner zu)
                let file = Path::new(&name)
                    .file_name()
                    .map(|n| dir.join(n))
                    .unwrap_or_else(|| dir.join("skin.acs5"));
                if file.exists() {
                    let pane = MsgPane::open(
                        self.form.menu_look(),
                        title,
                        &trf("addon.ask_replace", &[("name", &name)]),
                        vec![
                            ("yes".into(), tr("addon.replace").into()),
                            ("no".into(), tr("pl.ask.no").into()),
                        ],
                        1,
                    );
                    self.addon_pending = Some(AddonPending::Replace(file, data, limited));
                    self.msg_show(MsgPurpose::AddonReplace, pane);
                    return true;
                }
                self.write_skin(&file, &data, limited)
            }
            Ok(Addon::Plugin) => {
                self.notice(title, tr("addon.plugin"));
                true
            }
            Err(AddonError::Unsafe(n)) => {
                self.notice(title, &trf("addon.unsafe", &[("name", &n)]));
                true
            }
            Err(AddonError::Invalid(_)) => {
                self.notice(title, tr("addon.invalid"));
                true
            }
        }
    }

    /// Skin-Datei schreiben und „Anwenden?“ anbieten.
    fn write_skin(&mut self, file: &Path, data: &[u8], limited: bool) -> bool {
        let title = tr("addon.title");
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(file, data));
        if let Err(e) = written {
            self.notice(
                title,
                &trf(
                    "addon.write_failed",
                    &[("name", &name), ("error", &e.to_string())],
                ),
            );
            return true;
        }
        let mut text = trf("addon.installed", &[("name", &name)]);
        if limited {
            text.push('\n');
            text.push_str(tr("addon.limited"));
        }
        eprintln!("{title}: {text}");
        let pane = MsgPane::open(
            self.form.menu_look(),
            title,
            &text,
            vec![
                ("apply".into(), tr("addon.apply").into()),
                ("ok".into(), tr("msg.ok").into()),
            ],
            0,
        );
        self.addon_pending = Some(AddonPending::Apply(file.to_path_buf()));
        self.msg_show(MsgPurpose::AddonApply, pane);
        true
    }

    /// J1: Doppelklick auf eine Skin-Datei (`jamps-format.md` §5): installieren und sofort
    /// anwenden (ohne Rückfrage; gleichnamige Datei wird ersetzt).
    pub fn install_and_apply(&mut self, path: &Path) -> jam_render::window::Reaction {
        let Some(dir) = self.install_dir() else {
            self.notice(tr("addon.title"), tr("addon.no_dir"));
            return jam_render::window::Reaction {
                redraw: true,
                ..Default::default()
            };
        };
        match copy_skin_into(path, &dir) {
            Ok(to) => self.switch_skin(&to),
            Err(e) => {
                self.notice(tr("addon.title"), &e);
                jam_render::window::Reaction {
                    redraw: true,
                    ..Default::default()
                }
            }
        }
    }

    /// Antwort im Meldungsfenster (`AddonReplace`: „yes“, `AddonApply`: „apply“).
    pub(super) fn addon_answer(
        &mut self,
        purpose: MsgPurpose,
        id: &str,
    ) -> jam_render::window::Reaction {
        let pending = self.addon_pending.take();
        match (purpose, id, pending) {
            (MsgPurpose::AddonReplace, "yes", Some(AddonPending::Replace(file, data, limited))) => {
                self.write_skin(&file, &data, limited);
            }
            (MsgPurpose::AddonApply, "apply", Some(AddonPending::Apply(file))) => {
                return self.switch_skin(&file);
            }
            _ => {}
        }
        jam_render::window::Reaction {
            redraw: true,
            ..Default::default()
        }
    }

    /// Wartende Entscheidung (Tests).
    #[cfg(test)]
    pub fn addon_pending(&self) -> Option<&AddonPending> {
        self.addon_pending.as_ref()
    }
}

/// Paket lesen (höchstens wie ein Skin groß, H2).
fn read_package(path: &Path) -> Result<Vec<u8>, String> {
    let shown = path.display().to_string();
    let meta = std::fs::metadata(path).map_err(|e| {
        trf(
            "addon.unreadable",
            &[("name", &shown), ("error", &e.to_string())],
        )
    })?;
    if meta.len() > jam_skin_format::MAX_UNPACKED as u64 {
        return Err(tr("addon.invalid").to_owned());
    }
    std::fs::read(path).map_err(|e| {
        trf(
            "addon.unreadable",
            &[("name", &shown), ("error", &e.to_string())],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msgwin::MsgAction;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jam-addon-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn window(skins: &Path) -> FormWindow {
        let (skin, _) = super::super::load_skin(&crate::testskin::acs5_playlist()).unwrap();
        let mut win = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        win.set_skin(&skins.join("laufend.acs5"), Some(skins.to_path_buf()));
        win
    }

    /// Testfälle 1–4 der Spec über das Fenster: installiert (mit Rückfrage beim Ersetzen),
    /// Plugin-Meldung, kein gültiges Paket, unsicherer Pfad.
    #[test]
    fn install_cases() {
        let d = dir("cases");
        let skins = d.join("skins");
        let mut win = window(&skins);
        let skin = crate::testskin::acs5_playlist();
        let pkg = d.join("Test.aimppack");
        std::fs::write(&pkg, addon::write_zip(&[("Test.acs5", &skin, true)])).unwrap();
        assert!(is_addon(&pkg) && is_addon(Path::new("x.ZIP")) && !is_addon(Path::new("x.acs5")));
        assert!(win.install_addon(&pkg));
        assert_eq!(std::fs::read(skins.join("Test.acs5")).unwrap(), skin);
        assert_eq!(
            win.addon_pending(),
            Some(&AddonPending::Apply(skins.join("Test.acs5")))
        );
        win.msg_action(MsgAction::Button("ok".into()));
        assert_eq!(win.addon_pending(), None);
        // noch einmal: Rückfrage, „Nein“ lässt die Datei
        std::fs::write(skins.join("Test.acs5"), b"alt").unwrap();
        win.install_addon(&pkg);
        assert!(matches!(
            win.addon_pending(),
            Some(AddonPending::Replace(..))
        ));
        win.msg_action(MsgAction::Button("no".into()));
        assert_eq!(std::fs::read(skins.join("Test.acs5")).unwrap(), b"alt");
        // „Ersetzen“, dann „Anwenden“
        win.install_addon(&pkg);
        win.msg_action(MsgAction::Button("yes".into()));
        assert_eq!(std::fs::read(skins.join("Test.acs5")).unwrap(), skin);
        win.msg_action(MsgAction::Button("apply".into()));
        assert_eq!(win.skin_path(), Some(skins.join("Test.acs5").as_path()));
        // Plugin, ungültig, unsicher: nichts Neues im Ordner
        let before = std::fs::read_dir(&skins).unwrap().count();
        for (name, files) in [
            ("plug.aimppack", vec![("plug/plug.dll", &b"MZ"[..])]),
            ("zwei.zip", vec![("a.acs5", &b"1"[..]), ("b.acs5", b"2")]),
            ("boese.zip", vec![("../x.acs5", &b"1"[..])]),
        ] {
            let f: Vec<(&str, &[u8], bool)> = files.iter().map(|(n, d)| (*n, *d, false)).collect();
            let p = d.join(name);
            std::fs::write(&p, addon::write_zip(&f)).unwrap();
            assert!(win.install_addon(&p));
            assert_eq!(win.addon_pending(), None, "{name}");
            win.msg_action(MsgAction::Button("ok".into()));
        }
        assert_eq!(std::fs::read_dir(&skins).unwrap().count(), before);
        assert!(!d.join("x.acs5").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// J1: `.jamps` direkt installieren (Dateiauswahl/Ziehen: mit „Anwenden?“), per
    /// Doppelklick sofort angewendet; unbekannte erforderliche Erweiterung: abgelehnt.
    #[test]
    fn install_jamps_file() {
        let d = dir("jamps");
        let skins = d.join("skins");
        let mut win = window(&skins);
        let mut skin = jam_skin_format::read_skin(&crate::testskin::acs5_playlist())
            .unwrap()
            .skin;
        let data = jam_skin_format::write_jamps(&skin, &[1; 16]).unwrap().data;
        let src = d.join("Neu.jamps");
        std::fs::write(&src, &data).unwrap();
        assert!(is_skin_file(&src) && is_installable(&src) && !is_addon(&src));
        assert!(win.install_addon(&src));
        assert_eq!(std::fs::read(skins.join("Neu.jamps")).unwrap(), data);
        assert_eq!(
            win.addon_pending(),
            Some(&AddonPending::Apply(skins.join("Neu.jamps")))
        );
        win.msg_action(MsgAction::Button("ok".into()));
        // Doppelklick: sofort angewendet
        std::fs::remove_file(skins.join("Neu.jamps")).unwrap();
        win.install_and_apply(&src);
        assert_eq!(win.skin_path(), Some(skins.join("Neu.jamps").as_path()));
        // erforderliche unbekannte Erweiterung: nichts installiert
        skin.info
            .get_or_insert_with(Default::default)
            .set_meta("JamExtensions", "jam.Foo:required");
        let bad = d.join("Neu2.jamps");
        std::fs::write(
            &bad,
            jam_skin_format::write_jamps(&skin, &[1; 16]).unwrap().data,
        )
        .unwrap();
        assert!(win.install_addon(&bad));
        assert_eq!(win.addon_pending(), None);
        assert!(!skins.join("Neu2.jamps").exists());
        let e = copy_skin_into(&bad, &skins).unwrap_err();
        assert!(e.contains("jam.Foo"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
