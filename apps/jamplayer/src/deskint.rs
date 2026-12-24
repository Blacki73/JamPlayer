//! S12 (BUG-069): Desktop-Integration des AppImage (abschaltbar, Rückfrage 511).
//!
//! Unter Wayland sucht die Anwendungsleiste das Symbol über die Desktop-Datei mit dem Namen der
//! `app_id` (`io.github.blacki73.JamPlayer.desktop`). Das .deb installiert sie; ein AppImage
//! bringt sie nur im eigenen Abbild mit. Läuft der Player als AppImage (`APPIMAGE` gesetzt)
//! und findet sich in keinem Datenordner (`XDG_DATA_HOME`, `XDG_DATA_DIRS`) eine solche Datei,
//! legt er eine eigene an – mit `Exec` auf das AppImage und der Markierung
//! `X-JamPlayer-AppImage=true` – sowie die Symbole (32, 64, 128 px) unter
//! `<XDG_DATA_HOME>/icons/hicolor/<n>x<n>/apps/`. Eine eigene Datei wird nachgeführt, wenn das
//! AppImage an einem anderen Ort liegt. Abschalten: Einstellung
//! `appimage_desktop_integration = false`; dann entfernt der Player seine eigenen Dateien
//! wieder (fremde Desktop-Dateien bleiben unberührt). Zusätzlich setzt das Fenster sein Bild
//! über `xdg-toplevel-icon-v1`, wo der Compositor es anbietet (jam-render).

use std::path::{Path, PathBuf};

/// Markierung der eigenen Desktop-Datei.
pub const MARK: &str = "X-JamPlayer-AppImage=true";

/// Orte der Integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// `XDG_DATA_HOME` (Vorgabe `~/.local/share`)
    pub data_home: PathBuf,
    /// `XDG_DATA_DIRS` (Vorgabe `/usr/local/share:/usr/share`)
    pub data_dirs: Vec<PathBuf>,
}

impl Places {
    /// Aus der Umgebung; `None` ohne Persönlichen Ordner.
    pub fn from_env(env: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Option<Places> {
        let nonempty = |k: &str| env(k).filter(|v| !v.is_empty());
        let data_home = match nonempty("XDG_DATA_HOME") {
            Some(d) => PathBuf::from(d),
            None => PathBuf::from(nonempty("HOME")?).join(".local/share"),
        };
        let dirs = nonempty("XDG_DATA_DIRS")
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let data_dirs = dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .collect();
        Some(Places {
            data_home,
            data_dirs,
        })
    }

    fn desktop_file(&self, app_id: &str) -> PathBuf {
        self.data_home
            .join("applications")
            .join(format!("{app_id}.desktop"))
    }

    fn icon_file(&self, app_id: &str, size: u32) -> PathBuf {
        self.data_home
            .join(format!("icons/hicolor/{size}x{size}/apps"))
            .join(format!("{app_id}.png"))
    }
}

/// Was geschehen ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// eine Desktop-Datei (fremd oder vom Paket) ist vorhanden – nichts zu tun
    Present,
    /// eigene Dateien angelegt bzw. nachgeführt
    Installed,
    /// eigene Dateien schon aktuell
    UpToDate,
    /// abgeschaltet; eigene Dateien entfernt (falls vorhanden)
    Removed,
}

/// Inhalt der eigenen Desktop-Datei: die mitgelieferte Datei mit `Exec`/`TryExec` auf das
/// AppImage und der Markierung.
pub fn desktop_text(template: &str, appimage: &Path) -> String {
    let quoted = format!(
        "\"{}\"",
        appimage.display().to_string().replace('"', "\\\"")
    );
    let mut out = String::new();
    for line in template.lines() {
        if line.starts_with("Exec=") {
            let rest = line
                .trim_start_matches("Exec=")
                .split_once(' ')
                .map(|(_, r)| format!(" {r}"))
                .unwrap_or_default();
            out.push_str(&format!("Exec={quoted}{rest}\n"));
            out.push_str(&format!("TryExec={}\n", appimage.display()));
        } else if !line.starts_with("TryExec=") && line != MARK {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str(MARK);
    out.push('\n');
    out
}

/// Integration ein- bzw. abschalten (`enabled`). `template`: mitgelieferte Desktop-Datei;
/// `icons`: (Kantenlänge, PNG-Daten).
pub fn apply(
    places: &Places,
    app_id: &str,
    appimage: &Path,
    template: &str,
    icons: &[(u32, &[u8])],
    enabled: bool,
) -> std::io::Result<Outcome> {
    let own = places.desktop_file(app_id);
    let ours = std::fs::read_to_string(&own)
        .ok()
        .filter(|t| t.lines().any(|l| l == MARK));
    if !enabled {
        if ours.is_some() {
            std::fs::remove_file(&own)?;
            for (n, _) in icons {
                let _ = std::fs::remove_file(places.icon_file(app_id, *n));
            }
        }
        return Ok(Outcome::Removed);
    }
    // fremde Desktop-Datei (Paket, Benutzer, anderes Integrationswerkzeug)
    let elsewhere = places
        .data_dirs
        .iter()
        .map(|d| d.join("applications").join(format!("{app_id}.desktop")))
        .chain(std::iter::once(own.clone()).filter(|_| ours.is_none()))
        .any(|p| p.is_file());
    if elsewhere {
        return Ok(Outcome::Present);
    }
    let want = desktop_text(template, appimage);
    let icons_ok = icons
        .iter()
        .all(|(n, b)| std::fs::read(places.icon_file(app_id, *n)).is_ok_and(|x| x == *b));
    if ours.as_deref() == Some(want.as_str()) && icons_ok {
        return Ok(Outcome::UpToDate);
    }
    for (n, b) in icons {
        let p = places.icon_file(app_id, *n);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&p, b)?;
    }
    if let Some(d) = own.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = own.with_extension("desktop.tmp");
    std::fs::write(&tmp, want)?;
    std::fs::rename(&tmp, &own)?;
    Ok(Outcome::Installed)
}

/// Beim Start der Skin-Oberfläche: im AppImage die Integration nach der Einstellung anwenden.
/// Fehler nur als Hinweis.
pub fn on_start(enabled: bool) {
    let Some(appimage) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return;
    };
    let Some(places) = Places::from_env(&|k| std::env::var_os(k)) else {
        return;
    };
    let icons = jam_render::icon::png_files();
    match apply(
        &places,
        jam_render::icon::APP_ID,
        &appimage,
        TEMPLATE,
        &icons,
        enabled,
    ) {
        Ok(Outcome::Installed) => eprintln!(
            "Hinweis: Desktop-Datei für das AppImage angelegt ({})",
            places.desktop_file(jam_render::icon::APP_ID).display()
        ),
        Ok(_) => {}
        Err(e) => eprintln!("Hinweis: Desktop-Integration nicht möglich ({e})"),
    }
}

/// Mitgelieferte Desktop-Datei des Players.
const TEMPLATE: &str =
    include_str!("../../../packaging/common/io.github.blacki73.JamPlayer.desktop");

#[cfg(test)]
mod tests {
    use super::*;

    fn places(dir: &Path) -> Places {
        Places {
            data_home: dir.join("home"),
            data_dirs: vec![dir.join("sys")],
        }
    }

    /// Ohne fremde Desktop-Datei: eigene Datei mit `Exec` auf das AppImage und Symbole; beim
    /// zweiten Start aktuell; anderer Ort des AppImage → nachgeführt; abgeschaltet → entfernt.
    /// Mit Desktop-Datei des Pakets: nichts. Alles im Testordner.
    #[test]
    fn appimage_desktop_integration() {
        let dir = std::env::temp_dir().join(format!("jam-s12-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = places(&dir);
        let id = jam_render::icon::APP_ID;
        let icons: Vec<(u32, &[u8])> = vec![(32, b"png32"), (64, b"png64")];
        let ai = Path::new("/opt/Jam Player/JamPlayer-0.12.0-x86_64.AppImage");
        let out = apply(&p, id, ai, TEMPLATE, &icons, true).unwrap();
        assert_eq!(out, Outcome::Installed);
        let text = std::fs::read_to_string(p.desktop_file(id)).unwrap();
        assert!(
            text.contains("Exec=\"/opt/Jam Player/JamPlayer-0.12.0-x86_64.AppImage\" %U"),
            "{text}"
        );
        assert!(text.contains("Icon=io.github.blacki73.JamPlayer"));
        assert!(text.contains("StartupWMClass=io.github.blacki73.JamPlayer"));
        assert!(text.lines().any(|l| l == MARK));
        assert_eq!(std::fs::read(p.icon_file(id, 64)).unwrap(), b"png64");
        assert_eq!(
            apply(&p, id, ai, TEMPLATE, &icons, true).unwrap(),
            Outcome::UpToDate
        );
        let moved = Path::new("/home/x/JamPlayer.AppImage");
        assert_eq!(
            apply(&p, id, moved, TEMPLATE, &icons, true).unwrap(),
            Outcome::Installed
        );
        assert!(std::fs::read_to_string(p.desktop_file(id))
            .unwrap()
            .contains("Exec=\"/home/x/JamPlayer.AppImage\" %U"));
        // abgeschaltet: eigene Dateien weg
        assert_eq!(
            apply(&p, id, moved, TEMPLATE, &icons, false).unwrap(),
            Outcome::Removed
        );
        assert!(!p.desktop_file(id).exists() && !p.icon_file(id, 32).exists());
        // Desktop-Datei des Pakets vorhanden: nichts anlegen
        let sys = dir.join("sys/applications");
        std::fs::create_dir_all(&sys).unwrap();
        std::fs::write(sys.join(format!("{id}.desktop")), TEMPLATE).unwrap();
        assert_eq!(
            apply(&p, id, ai, TEMPLATE, &icons, true).unwrap(),
            Outcome::Present
        );
        assert!(!p.desktop_file(id).exists());
        // fremde Datei im Persönlichen Ordner bleibt auch beim Abschalten
        std::fs::remove_dir_all(dir.join("sys")).unwrap();
        std::fs::create_dir_all(p.desktop_file(id).parent().unwrap()).unwrap();
        std::fs::write(p.desktop_file(id), TEMPLATE).unwrap();
        assert_eq!(
            apply(&p, id, ai, TEMPLATE, &icons, true).unwrap(),
            Outcome::Present
        );
        apply(&p, id, ai, TEMPLATE, &icons, false).unwrap();
        assert!(p.desktop_file(id).exists(), "fremde Datei bleibt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn places_from_env() {
        let env = |k: &str| match k {
            "HOME" => Some("/home/u".into()),
            _ => None,
        };
        let p = Places::from_env(&env).unwrap();
        assert_eq!(p.data_home, PathBuf::from("/home/u/.local/share"));
        assert_eq!(
            p.data_dirs,
            [
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share")
            ]
        );
        let env = |k: &str| match k {
            "XDG_DATA_HOME" => Some("/d".into()),
            "XDG_DATA_DIRS" => Some("/a:/b".into()),
            _ => None,
        };
        let p = Places::from_env(&env).unwrap();
        assert_eq!(p.data_home, PathBuf::from("/d"));
        assert_eq!(p.data_dirs.len(), 2);
    }
}
