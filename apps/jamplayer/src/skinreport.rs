//! H5b: Bericht zur Bedienbarkeit eines Skins (`jamplayer --skin-report DATEI`), Markdown auf
//! stdout. Gedacht für die Bedienprobe mit fremden Skins, die das Implementierungs-Team nicht
//! lesen darf: Das Spec-Team lässt den Bericht lokal laufen und meldet die Lücken.
//!
//! Inhalt: Zeiten je Ladestufe (Datei, Container, Umwandeln, Formulare, erstes Bild), Format
//! und Ressourcen je Art, Warnungen, Klassen je Formular, verwendete Aktionen mit Stand der
//! Unterstützung, unbekannte `PopupMenu`-Werte, Bindings ohne Quelle (Ruhezustand ohne
//! Sitzung) und Skriptfehler nach dem ersten Bild.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jam_render::window::WindowContent;
use jam_skin_engine::{ActionHandler, Form, NodeKind, PopupMenu};
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::{read_skin, ResourceKind};

use super::{Commands, FormWindow, Handler, MAIN_FORM};
use crate::actnames::own_action_name;

/// Was über alle Formulare gesammelt wird.
#[derive(Default)]
struct Findings {
    /// Klasse → Anzahl
    classes: BTreeMap<String, usize>,
    /// Aktion → Formulare
    actions: BTreeMap<String, BTreeSet<String>>,
    /// Aktionen, die die Engine als Pin bzw. Befehl eines Elements behandelt (H5c)
    element_actions: BTreeMap<String, &'static str>,
    /// unbekannte Menüs → Formulare
    menus: BTreeMap<String, BTreeSet<String>>,
    /// Quelle.Pin ohne Wert → Formulare
    sources: BTreeMap<String, BTreeSet<String>>,
    /// Knöpfe ohne Aktion, Menü und Skript-Ereignis („Formular: Name“)
    idle_buttons: Vec<String>,
}

impl Findings {
    fn add_form(&mut self, f: &Form) {
        let form = f.name().to_owned();
        for n in f.nodes() {
            *self
                .classes
                .entry(n.class_or_link().to_owned())
                .or_default() += 1;
            // Knöpfe geben ihre Aktion an die Aktions-Schnittstelle (Leisten, Register usw.
            // verwenden `Action`-Bindings innerhalb der Engine)
            let button = n.kind == NodeKind::Control
                && (n.class.eq_ignore_ascii_case("Button")
                    || n.class.eq_ignore_ascii_case("Switch"));
            let prop = |name: &str| {
                n.properties
                    .iter()
                    .find(|p| {
                        p.get_attr("name")
                            .is_some_and(|a| a.eq_ignore_ascii_case(name))
                    })
                    .and_then(|p| p.get_attr("value"))
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
            };
            let menu = prop("PopupMenu");
            if button {
                let has_action = n.bindings.iter().any(|b| {
                    b.target_pin.eq_ignore_ascii_case("Action") && !b.source.trim().is_empty()
                });
                let has_event = n.properties.iter().any(|p| {
                    p.get_attr("name")
                        .is_some_and(|a| a.get(..2).is_some_and(|h| h.eq_ignore_ascii_case("On")))
                        && p.get_attr("value").is_some_and(|v| !v.trim().is_empty())
                });
                if !has_action && menu.is_none() && !has_event {
                    self.idle_buttons.push(format!(
                        "{form}: {}",
                        n.name.as_deref().unwrap_or("(ohne Namen)")
                    ));
                }
            }
            if let Some(v) = menu.filter(|v| PopupMenu::parse(v).is_none()) {
                self.menus
                    .entry(v.to_owned())
                    .or_default()
                    .insert(form.clone());
            }
            for b in &n.bindings {
                let (s, p) = (b.source.trim(), b.source_pin.trim());
                if s.is_empty() {
                    continue;
                }
                if b.target_pin.eq_ignore_ascii_case("Action") {
                    if !button {
                        continue;
                    }
                    let a = if p.is_empty() || p.eq_ignore_ascii_case("Action") {
                        s.to_owned()
                    } else {
                        format!("{s}.{p}")
                    };
                    if let Some(kind) = f.pin_action_kind(s, p) {
                        self.element_actions.insert(a.clone(), kind);
                    }
                    self.actions.entry(a).or_default().insert(form.clone());
                } else if f.pin_value(s, p).is_none() {
                    self.sources
                        .entry(format!("{s}.{p}"))
                        .or_default()
                        .insert(form.clone());
                }
            }
        }
        for (i, _) in f.nodes().iter().enumerate() {
            if let Some(d) = f.docked_form(i) {
                self.add_form(d);
            }
        }
        for name in f.undocked_form_names() {
            if let Some(d) = f.undocked_form(name) {
                self.add_form(d);
            }
        }
    }
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

fn kind_label(k: ResourceKind) -> String {
    format!("{k:?}")
}

fn forms_list(s: &BTreeSet<String>) -> String {
    s.iter().cloned().collect::<Vec<_>>().join(", ")
}

/// Bericht für die Skin-Datei `path`.
pub fn skin_report(path: &Path) -> Result<String, String> {
    let mut out = String::new();
    let t0 = Instant::now();
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let t_file = t0.elapsed();
    let t = Instant::now();
    let loaded = read_skin(&data).map_err(|e| e.to_string())?;
    let t_read = t.elapsed();
    let t = Instant::now();
    let migrated = migrate_skin(&loaded.skin).map_err(|e| e.to_string())?;
    let t_migrate = t.elapsed();
    let skin = migrated.skin;
    let t = Instant::now();
    let mut win = FormWindow::load(&skin, MAIN_FORM, "Bericht".into())?;
    let t_forms = t.elapsed();
    let t = Instant::now();
    let size = win.initial_size();
    win.render(size);
    let t_draw = t.elapsed();

    let _ = writeln!(out, "# Skin-Bericht: {}\n", path.display());
    let _ = writeln!(out, "Erzeugt von `jamplayer --skin-report` (H5b).\n");
    let _ = writeln!(out, "## Laden\n");
    let _ = writeln!(out, "| Stufe | Zeit |\n|---|---|");
    for (k, v) in [
        ("Datei lesen", t_file),
        ("Container lesen", t_read),
        ("Umwandeln", t_migrate),
        ("Formulare laden (mit Nebenfenstern)", t_forms),
        ("Erstes Bild", t_draw),
        ("Gesamt", t_file + t_read + t_migrate + t_forms + t_draw),
    ] {
        let _ = writeln!(out, "| {k} | {} |", ms(v));
    }
    let _ = writeln!(
        out,
        "\nFormat: {} · Größe {:.2} MiB · Fenster {}×{}\n",
        loaded.skin.format,
        data.len() as f64 / 1048576.0,
        size.0,
        size.1
    );
    let mut kinds: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for r in &loaded.skin.resources {
        let e = kinds.entry(kind_label(r.kind)).or_default();
        e.0 += 1;
        e.1 += r.data.len();
    }
    let _ = writeln!(out, "| Art | Anzahl | Bytes |\n|---|---|---|");
    for (k, (n, b)) in &kinds {
        let _ = writeln!(out, "| {k} | {n} | {b} |");
    }

    // Formulare: Haupt-, Neben- und eingebettete
    let mut f = Findings::default();
    let mut names = vec![win.form.name().to_owned()];
    f.add_form(&win.form);
    if let Some(eq) = &win.eq {
        names.push(eq.form.name().to_owned());
        f.add_form(&eq.form);
    }
    for p in [
        &win.forms.infobox,
        &win.forms.qfi,
        &win.forms.tray,
        &win.forms.library,
    ]
    .into_iter()
    .flatten()
    {
        names.push(p.form.name().to_owned());
        f.add_form(&p.form);
    }
    let _ = writeln!(out, "\n## Formulare\n\n{}", names.join(", "));
    let docked = win.form.docked_form_names().join(", ");
    if !docked.is_empty() {
        let _ = writeln!(out, "\nEingebettet: {docked}");
    }

    let mut warnings: Vec<String> = loaded.warnings.iter().map(|w| w.to_string()).collect();
    warnings.extend(migrated.warnings.iter().map(|w| w.to_string()));
    warnings.extend(win.form.warnings());
    if let Some(eq) = &win.eq {
        warnings.extend(eq.form.warnings());
    }
    let mut errors = win.form.take_script_errors();
    for p in win.forms.forms_mut() {
        warnings.extend(p.form.warnings());
        errors.extend(p.form.take_script_errors());
    }
    if let Some(eq) = win.eq.as_mut() {
        errors.extend(eq.form.take_script_errors());
    }
    let dedup = |v: Vec<String>| {
        let mut seen = BTreeSet::new();
        v.into_iter()
            .filter(|w| seen.insert(w.clone()))
            .collect::<Vec<_>>()
    };
    let section = |out: &mut String, title: &str, items: &[String]| {
        let _ = writeln!(out, "\n## {title} ({})\n", items.len());
        for w in items {
            let _ = writeln!(out, "- {w}");
        }
    };
    section(&mut out, "Warnungen", &dedup(warnings));
    section(&mut out, "Skriptfehler", &dedup(errors));

    // Aktionen: Probe gegen die Aktions-Schnittstelle des Fensters
    let probe = Handler(Arc::new(Commands::default()));
    let _ = writeln!(
        out,
        "\n## Aktionen ({})\n\n| Aktion (Skin) | eigener Name | unterstützt | Formulare |\n|---|---|---|---|",
        f.actions.len()
    );
    for (a, forms) in &f.actions {
        let ok = match f.element_actions.get(a) {
            Some(&kind) => format!("ja ({kind})"),
            None if probe.execute(a) => "ja".to_owned(),
            None => "nein".to_owned(),
        };
        let _ = writeln!(
            out,
            "| {a} | {} | {ok} | {} |",
            own_action_name(a),
            forms_list(forms)
        );
    }
    let _ = writeln!(
        out,
        "\n## Unbekannte Menüs ({})\n\n| PopupMenu | Formulare |\n|---|---|",
        f.menus.len()
    );
    for (m, forms) in &f.menus {
        let _ = writeln!(out, "| {m} | {} |", forms_list(forms));
    }
    let _ = writeln!(
        out,
        "\n## Bindings ohne Wert ({})\n\nQuelle.Pin ohne Wert im Ruhezustand (ohne Sitzung); Quellen, die erst \
         die Wiedergabe liefert, können hier stehen.\n\n| Quelle.Pin | Formulare |\n|---|---|",
        f.sources.len()
    );
    for (s, forms) in &f.sources {
        let _ = writeln!(out, "| {s} | {} |", forms_list(forms));
    }
    let _ = writeln!(
        out,
        "\n## Knöpfe ohne Aktion, Menü und Skript ({})\n",
        f.idle_buttons.len()
    );
    for b in &f.idle_buttons {
        let _ = writeln!(out, "- {b}");
    }
    let _ = writeln!(
        out,
        "\n## Klassen ({})\n\n| Klasse | Anzahl |\n|---|---|",
        f.classes.len()
    );
    for (c, n) in &f.classes {
        let _ = writeln!(out, "| {c} | {n} |");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testskin;

    /// Bericht über den ACS4-Testskin: Zeiten, Ressourcen, Aktionen mit Stand (`acQueueManager`
    /// des Testskins wird nicht unterstützt), Klassen.
    #[test]
    fn report_on_acs4_test_skin() {
        let dir = std::env::temp_dir().join(format!("jam-h5b-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Viele.acs4");
        std::fs::write(&file, testskin::acs4_many(20, 0)).unwrap();
        let r = skin_report(&file).unwrap();
        assert!(r.contains("| Container lesen |"), "{r}");
        assert!(r.contains("Format: ACS4"), "{r}");
        assert!(r.contains("| Image | "), "{r}");
        assert!(r.contains("| Script | 40 |"), "{r}");
        assert!(
            r.contains("| acPlayerPlayPause | player.play_pause | ja |"),
            "{r}"
        );
        assert!(r.contains("| acQueueManager | "), "{r}");
        assert!(r.contains("| nein |"), "{r}");
        assert!(r.contains("| LayoutContainer |"), "{r}");
        assert!(r.contains("## Skriptfehler (0)"), "{r}");
        // Leisten- und Register-Bindings sind keine Knopf-Aktionen
        assert!(!r.contains("| PLList.Viewport |"), "{r}");
        assert!(!r.contains("| prvPlaylistManager |"), "{r}");
        assert!(
            r.contains("## Knöpfe ohne Aktion, Menü und Skript ("),
            "{r}"
        );
        assert!(skin_report(&dir.join("fehlt.acs4")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
