//! Befehle des Ressourcen-Repositorys (Z3): Importieren mit Namenskonflikten, Ersetzen,
//! Exportieren, Umbenennen mit Verweis-Korrektur, Löschen mit Warnung, Ungenutzte finden,
//! Sprünge zwischen Ressourcen und Elementen. Alle Änderungen sind Schritte des Verlaufs.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_skin_format::{Resource, ResourceKind};

use super::{kind_label, Chooser, Cmd, Editor, Focus, Jump, Modal, PromptFor, Tab, UnusedItem};
use crate::edit::{Change, Step};
use crate::i18n::{tr, trf};
use crate::res::{self, Imported};

/// Laufender Import mehrerer Dateien: ein Schritt am Ende, Konflikte nacheinander.
#[derive(Debug, Clone, Default)]
pub struct ImportJob {
    queue: VecDeque<(String, Result<Imported, String>)>,
    changes: Vec<Change>,
    /// neu angelegte Namen (für eindeutige Namen innerhalb des Imports)
    added: Vec<String>,
    /// Länge der Ressourcenliste zu Beginn (neue Ressourcen werden angehängt)
    base: usize,
    errors: Vec<String>,
    /// zuletzt importiert (Art, Name)
    last: Option<(ResourceKind, String)>,
    /// Quelltexte importierter Skripte (Name, Text; `None` = FSXMLBIN ohne eigenen Text)
    texts: Vec<(String, Option<String>)>,
}

fn spawn(f: impl FnOnce() -> Choice + Send + 'static) -> Receiver<Choice> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}

impl Editor {
    /// Gewählte Ressource (Index in `Skin::resources`), nur in der Ressourcenansicht.
    pub(super) fn current_res(&self) -> Option<usize> {
        if self.tab != Tab::Resources {
            return None;
        }
        let m = self.model.as_ref()?;
        self.res_selected
            .and_then(|k| m.resources.get(k))
            .map(|r| r.index)
    }

    /// Schlüssel der gewählten Ressource (Namensgruppe, Name).
    pub(super) fn res_key(&self) -> Option<(u8, String)> {
        let m = self.model.as_ref()?;
        let r = m.resources.get(self.res_selected?)?;
        Some((res::name_group(r.kind), r.name.clone()))
    }

    /// Ressource nach Namensgruppe und Namen wählen (sonst die Auswahl begrenzen).
    pub(super) fn select_res(&mut self, group: u8, name: &str) {
        let Some(m) = &self.model else { return };
        let k = m
            .resources
            .iter()
            .position(|r| res::name_group(r.kind) == group && r.name.eq_ignore_ascii_case(name));
        let n = m.resources.len();
        self.res_selected = match k {
            Some(k) => Some(k),
            None => self
                .res_selected
                .map(|s| s.min(n.saturating_sub(1)))
                .filter(|_| n > 0),
        };
        if let Some(k) = self.res_selected {
            if !self.visible_resources().contains(&k) {
                self.res_filter.clear();
                self.res_unused_only = false;
            }
        }
        if self.tab == Tab::Resources {
            self.reveal_selected();
        }
    }

    /// Sprung aus dem Inspektor: Element im Baum bzw. Ressource in der Liste.
    pub(super) fn jump(&mut self, j: &Jump) {
        match j {
            Jump::Element(form, name) => {
                let k = self.model.as_ref().and_then(|m| {
                    m.tree
                        .iter()
                        .position(|e| m.forms[e.form].name == *form && e.name == *name)
                });
                if let Some(k) = k {
                    self.tab = Tab::Tree;
                    self.reveal_entry(k);
                    self.focus = Focus::List;
                }
            }
            Jump::Resource(idx) => {
                let k = self
                    .model
                    .as_ref()
                    .and_then(|m| m.resources.iter().position(|r| r.index == *idx));
                if let Some(k) = k {
                    self.tab = Tab::Resources;
                    self.res_selected = Some(k);
                    if !self.visible_resources().contains(&k) {
                        self.res_filter.clear();
                        self.res_unused_only = false;
                    }
                    self.insp_sel = None;
                    self.insp_scroll = 0;
                    self.focus = Focus::List;
                    self.reveal_selected();
                }
            }
        }
    }

    /// Befehle des Menüs „Ressourcen“.
    pub(super) fn run_res(&mut self, c: Cmd) {
        if self.chooser.is_some()
            && matches!(
                c,
                Cmd::Import | Cmd::Replace | Cmd::Export | Cmd::ExportOriginal | Cmd::ExportAll
            )
        {
            return;
        }
        match c {
            Cmd::Import => {
                let title = tr("chooser.import").to_owned();
                self.chooser = Some(Chooser::Import(spawn(move || {
                    chooser::choose(ChooseKind::Files, &title)
                })));
            }
            Cmd::Replace => {
                if let Some(i) = self.current_res() {
                    let title = tr("chooser.replace").to_owned();
                    self.chooser = Some(Chooser::Replace(
                        spawn(move || chooser::choose(ChooseKind::Files, &title)),
                        i,
                    ));
                }
            }
            Cmd::Export | Cmd::ExportOriginal => {
                let (Some(i), Some(m)) = (self.current_res(), &self.model) else {
                    return;
                };
                let png = c == Cmd::Export;
                let name = res::export_file_name(&m.skin.resources[i], png);
                let dir = m.path.parent().map(Path::to_owned).unwrap_or_default();
                let suggested = dir.join(name);
                let title = tr("chooser.export").to_owned();
                self.chooser = Some(Chooser::Export(
                    spawn(move || chooser::choose_save(&title, &suggested)),
                    i,
                    png,
                ));
            }
            Cmd::ExportAll => {
                let title = tr("chooser.export_all").to_owned();
                self.chooser = Some(Chooser::ExportAll(
                    spawn(move || chooser::choose(ChooseKind::Folder, &title)),
                    true,
                ));
            }
            Cmd::ResRename => {
                if let (Some(i), Some(m)) = (self.current_res(), &self.model) {
                    self.modal = Some(Modal::Prompt {
                        purpose: PromptFor::ResRename(i),
                        text: m.skin.resources[i].name.clone(),
                        error: None,
                    });
                }
            }
            Cmd::ResDelete => {
                if let Some(i) = self.current_res() {
                    self.ask_delete(i);
                }
            }
            Cmd::FindUnused => self.find_unused(),
            Cmd::ToggleUnused => {
                self.res_unused_only = !self.res_unused_only;
                self.tab = Tab::Resources;
                let v = self.visible_resources();
                if self.res_selected.is_none_or(|s| !v.contains(&s)) {
                    self.res_selected = v.first().copied();
                }
                self.res_scroll = 0;
            }
            _ => {}
        }
    }

    /// Bilddatei für die DPI-Variante `dpi` des Bilds `idx` wählen (Z4).
    pub(super) fn start_variant_import(&mut self, idx: usize, dpi: u32) {
        if self.chooser.is_some() {
            return;
        }
        let title = trf("chooser.variant", &[("dpi", &dpi.to_string())]);
        self.chooser = Some(Chooser::Variant(
            spawn(move || chooser::choose(ChooseKind::Files, &title)),
            idx,
            dpi,
        ));
    }

    // ---------- Import ----------

    /// Dateien lesen und importieren (ein Schritt; Konflikte werden gefragt).
    pub fn import_files(&mut self, paths: &[PathBuf]) {
        let Some(m) = &self.model else { return };
        let mut job = ImportJob {
            base: m.skin.resources.len(),
            ..ImportJob::default()
        };
        for p in paths {
            let file = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let r = std::fs::read(p)
                .map_err(|e| e.to_string())
                .and_then(|d| res::import_bytes(&file, &d));
            job.queue.push_back((file, r));
        }
        self.import = Some(job);
        self.tab = Tab::Resources;
        self.focus = Focus::List;
        self.import_continue();
    }

    /// Import mit bereits gelesenen Daten (Tests).
    #[cfg(test)]
    pub fn import_items(&mut self, items: Vec<(String, Result<Imported, String>)>) {
        let Some(m) = &self.model else { return };
        self.import = Some(ImportJob {
            base: m.skin.resources.len(),
            queue: items.into(),
            ..ImportJob::default()
        });
        self.tab = Tab::Resources;
        self.import_continue();
    }

    /// Nächste Datei des Imports; bei Namenskonflikt Dialog, am Ende ein Schritt.
    pub(super) fn import_continue(&mut self) {
        loop {
            let Some(job) = &mut self.import else { return };
            let Some((file, r)) = job.queue.pop_front() else {
                break;
            };
            let item = match r {
                Ok(i) => i,
                Err(e) => {
                    job.errors.push(format!("{file}: {e}"));
                    continue;
                }
            };
            let Some(m) = &self.model else { return };
            if let Some(existing) = res::name_taken(&m.skin, item.kind, &item.name, None) {
                self.modal = Some(Modal::Conflict {
                    item,
                    existing,
                    sel: 1,
                });
                return;
            }
            let job = self.import.as_mut().expect("Import");
            if job.added.iter().any(|a| a.eq_ignore_ascii_case(&item.name)) {
                let name = res::unique_name(&m.skin, item.kind, &item.name, &job.added);
                Self::add_item(job, Imported { name, ..item });
            } else {
                Self::add_item(job, item);
            }
        }
        self.import_finish();
    }

    fn add_item(job: &mut ImportJob, item: Imported) {
        let index = job.base + job.added.len();
        job.added.push(item.name.clone());
        job.last = Some((item.kind, item.name.clone()));
        if item.kind == ResourceKind::Script {
            job.texts.push((item.name.clone(), item.source.clone()));
        }
        job.changes.push(Change {
            index,
            before: None,
            after: Some(Resource {
                kind: item.kind,
                name: item.name,
                data: item.data,
            }),
        });
    }

    /// Konflikt entschieden: 0 = Ersetzen, 1 = Umbenennen, sonst Datei überspringen.
    pub(super) fn conflict_resolved(&mut self, item: Imported, existing: usize, choice: usize) {
        let Some(m) = &self.model else { return };
        let Some(job) = &mut self.import else { return };
        match choice {
            0 => {
                let old = m.skin.resources[existing].clone();
                job.last = Some((item.kind, old.name.clone()));
                if item.kind == ResourceKind::Script {
                    job.texts.push((old.name.clone(), item.source.clone()));
                }
                // schon ersetzt? dann die frühere Ersetzung überschreiben
                job.changes
                    .retain(|c| !(c.index == existing && c.before.is_some()));
                job.changes.push(Change {
                    index: existing,
                    before: Some(old.clone()),
                    after: Some(Resource {
                        kind: item.kind,
                        name: old.name,
                        data: item.data,
                    }),
                });
            }
            1 => {
                let name = res::unique_name(&m.skin, item.kind, &item.name, &job.added);
                Self::add_item(job, Imported { name, ..item });
            }
            _ => {}
        }
        self.import_continue();
    }

    fn import_finish(&mut self) {
        let Some(job) = self.import.take() else {
            return;
        };
        // Ersetzungen zuerst (Indizes bestehender Ressourcen), dann die angehängten
        let mut changes = job.changes;
        changes.sort_by_key(|c| c.before.is_none());
        let n = changes.len();
        if n > 0 {
            let sel = self.sel_key();
            let mut step = Step::new(trf("step.import", &[("n", &n.to_string())]), changes);
            for (name, text) in job.texts {
                let key = crate::script::text_key(&name);
                let before = self.history.text(&key).map(str::to_owned);
                if before != text {
                    step = step.text(key, before, text);
                }
            }
            self.push(step, sel);
            if let Some((kind, name)) = &job.last {
                self.tab = Tab::Resources;
                self.select_res(res::name_group(*kind), name);
            }
            self.info = Some(trf("info.imported", &[("n", &n.to_string())]));
        }
        if !job.errors.is_empty() {
            self.modal = Some(Modal::Report {
                title: tr("dlg.import_errors").to_owned(),
                lines: job.errors,
                scroll: 0,
            });
        }
    }

    // ---------- Ersetzen ----------

    /// Inhalt der Ressource `idx` durch die Datei ersetzen (Name bleibt).
    pub fn replace_from(&mut self, idx: usize, path: &Path) {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let r = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|d| res::import_bytes(&file, &d));
        match r {
            Ok(item) => {
                if let Err(e) = self.replace_with(idx, item, &file) {
                    self.message = Some(e);
                }
            }
            Err(e) => self.message = Some(format!("{file}: {e}")),
        }
    }

    /// Ersetzen mit gelesenem Inhalt (prüft die Art).
    pub fn replace_with(&mut self, idx: usize, item: Imported, file: &str) -> Result<(), String> {
        let m = self.model.as_ref().ok_or("")?;
        let old = m.skin.resources.get(idx).ok_or("")?.clone();
        if !res::replace_compatible(old.kind, item.kind) {
            return Err(trf(
                "err.replace_kind",
                &[("file", file), ("kind", kind_label(old.kind))],
            ));
        }
        let name = old.name.clone();
        let ch = Change {
            index: idx,
            before: Some(old.clone()),
            after: Some(Resource {
                kind: item.kind,
                name: name.clone(),
                data: item.data,
            }),
        };
        let sel = self.sel_key();
        let mut step = Step::new(trf("step.replace", &[("name", &name)]), vec![ch]);
        if item.kind == ResourceKind::Script {
            let key = crate::script::text_key(&name);
            let before = self.history.text(&key).map(str::to_owned);
            if before != item.source {
                step = step.text(key, before, item.source.clone());
            }
        }
        self.push(step, sel);
        self.select_res(res::name_group(item.kind), &name);
        Ok(())
    }

    // ---------- Export ----------

    /// Eine Ressource in die Datei `path` schreiben.
    pub fn export_to(&mut self, idx: usize, png: bool, path: &Path) {
        let Some(m) = &self.model else { return };
        let Some(r) = m.skin.resources.get(idx) else {
            return;
        };
        match res::export_bytes(r, png)
            .and_then(|d| std::fs::write(path, d).map_err(|e| e.to_string()))
        {
            Ok(()) => {
                self.message = None;
                self.info = Some(trf(
                    "info.exported",
                    &[("file", &path.display().to_string())],
                ));
            }
            Err(e) => self.message = Some(trf("err.export", &[("error", &e)])),
        }
    }

    /// Alle Ressourcen (ohne Layouts) in den Ordner `dir`; gleiche Dateinamen bekommen eine Zahl.
    pub fn export_all_to(&mut self, png: bool, dir: &Path) {
        let Some(m) = &self.model else { return };
        let mut used: Vec<String> = Vec::new();
        let mut n = 0;
        let mut errors = Vec::new();
        for r in m
            .skin
            .resources
            .iter()
            .filter(|r| r.kind != ResourceKind::Layout)
        {
            // gleiche Dateinamen (z. B. Bild und Bitmap gleichen Namens): Name_2.ext, Name_3.ext …
            let first = res::export_file_name(r, png);
            let (stem, ext) = first
                .rsplit_once('.')
                .map_or((first.as_str(), String::new()), |(a, b)| {
                    (a, format!(".{b}"))
                });
            let mut file = first.clone();
            let mut k = 2;
            while used.iter().any(|u| u.eq_ignore_ascii_case(&file)) {
                file = format!("{stem}_{k}{ext}");
                k += 1;
            }
            used.push(file.clone());
            match res::export_bytes(r, png)
                .and_then(|d| std::fs::write(dir.join(&file), d).map_err(|e| e.to_string()))
            {
                Ok(()) => n += 1,
                Err(e) => errors.push(format!("{}: {e}", r.name)),
            }
        }
        self.info = Some(trf(
            "info.exported_all",
            &[("n", &n.to_string()), ("dir", &dir.display().to_string())],
        ));
        if !errors.is_empty() {
            self.modal = Some(Modal::Report {
                title: tr("dlg.export_errors").to_owned(),
                lines: errors,
                scroll: 0,
            });
        }
    }

    // ---------- Umbenennen ----------

    /// Ressource umbenennen, Verweise nachziehen und die geänderten Stellen anzeigen.
    pub(super) fn res_rename(&mut self, idx: usize, new: &str) -> Result<(), String> {
        let m = self.model.as_ref().ok_or("")?;
        let old = m.skin.resources.get(idx).ok_or("")?.clone();
        if old.name == new {
            return Ok(());
        }
        let forms: Vec<String> = m.forms.iter().map(|f| f.name.clone()).collect();
        let notes = res::rename_notes(&m.skin, idx, &forms);
        let (changes, places) = res::rename(&m.skin, idx, new)?;
        let sel = self.sel_key();
        self.push(
            Step::new(
                trf("step.res_rename", &[("old", &old.name), ("new", new)]),
                changes,
            ),
            sel,
        );
        self.select_res(res::name_group(old.kind), new);
        let mut lines: Vec<String> = places.iter().map(res::Place::label).collect();
        if lines.is_empty() {
            lines.push(tr("res.no_refs").to_owned());
        }
        lines.extend(notes.into_iter().map(|n| format!("! {n}")));
        self.modal = Some(Modal::Report {
            title: trf("dlg.renamed", &[("n", &places.len().to_string())]),
            lines,
            scroll: 0,
        });
        Ok(())
    }

    // ---------- Löschen ----------

    /// Löschen: bei benutzter oder möglicherweise genutzter Ressource erst warnen.
    pub(super) fn ask_delete(&mut self, idx: usize) {
        let Some(m) = &self.model else { return };
        let Some(e) = m.resources.iter().find(|r| r.index == idx) else {
            return;
        };
        let mut lines: Vec<String> = e.uses.iter().map(|u| u.label(tr("res.schema"))).collect();
        if let Some(why) = &e.possibly {
            lines.push(format!("{}: {why}", tr("res.possibly")));
        }
        if lines.is_empty() {
            self.delete_resources(&[idx]);
        } else {
            self.modal = Some(Modal::ConfirmDelete {
                index: idx,
                lines,
                sel: 1,
            });
        }
    }

    /// Ressourcen löschen (ein Schritt).
    pub(super) fn delete_resources(&mut self, indices: &[usize]) {
        let Some(m) = &self.model else { return };
        let changes = res::delete_changes(&m.skin, indices);
        if changes.is_empty() {
            return;
        }
        let label = if changes.len() == 1 {
            trf(
                "step.res_delete",
                &[("name", &m.skin.resources[changes[0].index].name)],
            )
        } else {
            trf("step.res_delete_n", &[("n", &changes.len().to_string())])
        };
        let sel = self.sel_key();
        self.push(Step::new(label, changes), sel);
    }

    /// „Ungenutzte finden“: ungenutzte zum Löschen vorgewählt, möglicherweise genutzte mit Grund
    /// (nicht wählbar).
    pub(super) fn find_unused(&mut self) {
        let Some(m) = &self.model else { return };
        let mut items: Vec<UnusedItem> = m
            .resources
            .iter()
            .filter(|r| r.uses.is_empty())
            .map(|r| UnusedItem {
                index: r.index,
                label: format!("{} ({})", r.name, kind_label(r.kind)),
                reason: r.possibly.clone(),
                checked: r.possibly.is_none(),
            })
            .collect();
        items.sort_by_key(|i| i.reason.is_some());
        if items.is_empty() {
            self.info = Some(tr("info.no_unused").to_owned());
            return;
        }
        self.modal = Some(Modal::Unused {
            items,
            sel: 0,
            scroll: 0,
        });
    }
}
