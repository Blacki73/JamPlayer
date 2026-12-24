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

/// Ist `p` ein Add-on-Paket (nach der Endung)?
pub fn is_addon(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ADDON_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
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
        match addon::inspect(&data) {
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
}
