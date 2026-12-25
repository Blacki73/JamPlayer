//! Befehle des Editors (Z2): Eigenschaften übernehmen, Struktur ändern, Rückgängig/Wiederholen,
//! Speichern; dazu Menüs und Dialoge.

use std::path::{Path, PathBuf};

use jam_render::window::{Key, Reaction};
use jam_render::Rect;
use jam_skin_format::xml::{Element, XmlEncoding};
use jam_skin_format::{
    random_key, write_acs5, write_jamps, ContainerFormat, Resource, ResourceKind,
};

use super::{redraw, After, Cmd, Editor, Focus, Menu, Modal, PromptFor, Tab, MENU_ROW};
use crate::arrange::Align;
use crate::edit::{self, Change, ElPath, Place, PropKey, Step};
use crate::editors::{self, FieldEditor, Output};
use crate::i18n::{tr, trf};
use crate::inspect::{Default as Dflt, EditKind, ResKind};

/// Pfad mit Endung `.acs5` (fehlt sie, wird sie angehängt).
pub fn with_acs5_extension(p: &Path) -> PathBuf {
    match p.extension() {
        Some(e) if e.eq_ignore_ascii_case("acs5") => p.to_owned(),
        _ => {
            let mut s = p.as_os_str().to_owned();
            s.push(".acs5");
            PathBuf::from(s)
        }
    }
}

/// J1: Endung für „Speichern unter“: `.acs5` und `.jamps` bleiben, sonst `.acs5` angehängt.
pub fn with_skin_extension(p: &Path) -> PathBuf {
    match p.extension() {
        Some(e) if e.eq_ignore_ascii_case("jamps") => p.to_owned(),
        _ => with_acs5_extension(p),
    }
}

/// J1: Wird `path` als `.jamps` geschrieben (nach der Endung)?
pub fn is_jamps_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("jamps"))
}

/// Datei sicher schreiben: Temp-Datei im selben Ordner, `fsync`, Umbenennen.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Klassen für „Element anlegen“ (Rückfrage 342): die Klassen der Spec E0 (ohne `TASE`,
/// ohne Doppelte), dazu die Hintergrundklassen `Layout…` des Katalogs.
pub fn element_classes() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in crate::defaults::CLASSES {
        let n = c.class.trim_start_matches("TASE").to_owned();
        if !out.contains(&n) {
            out.push(n);
        }
    }
    for c in crate::catalog::CATALOG {
        if c.class.starts_with("Layout") && !out.iter().any(|x| x == c.class) {
            out.push(c.class.to_owned());
        }
    }
    out
}

/// Einträge eines Menüs (`None` = Trennlinie).
pub fn menu_items(m: Menu) -> Vec<Option<Cmd>> {
    match m {
        Menu::File => vec![
            Some(Cmd::NewSkin),
            Some(Cmd::Open),
            Some(Cmd::Save),
            Some(Cmd::SaveAs),
            Some(Cmd::ExportAcs5),
            None,
            Some(Cmd::Quit),
        ],
        Menu::Edit => vec![
            Some(Cmd::Undo),
            Some(Cmd::Redo),
            None,
            Some(Cmd::Cut),
            Some(Cmd::Copy),
            Some(Cmd::Paste),
            None,
            Some(Cmd::NewElement),
            Some(Cmd::Duplicate),
            Some(Cmd::Rename),
            Some(Cmd::Delete),
            None,
            Some(Cmd::MoveUp),
            Some(Cmd::MoveDown),
            Some(Cmd::Outdent),
            Some(Cmd::Indent),
            None,
            Some(Cmd::NewForm),
            Some(Cmd::CloneForm),
            Some(Cmd::DeleteForm),
            None,
            Some(Cmd::NewHandler),
        ],
        Menu::Arrange => vec![
            Some(Cmd::Align(Align::Left)),
            Some(Cmd::Align(Align::HCenter)),
            Some(Cmd::Align(Align::Right)),
            None,
            Some(Cmd::Align(Align::Top)),
            Some(Cmd::Align(Align::VCenter)),
            Some(Cmd::Align(Align::Bottom)),
            None,
            Some(Cmd::Align(Align::DistributeH)),
            Some(Cmd::Align(Align::DistributeV)),
            None,
            Some(Cmd::ToggleGrid),
        ],
        Menu::Res => vec![
            Some(Cmd::Import),
            Some(Cmd::Replace),
            None,
            Some(Cmd::Export),
            Some(Cmd::ExportOriginal),
            Some(Cmd::ExportAll),
            None,
            Some(Cmd::ResRename),
            Some(Cmd::ResDelete),
            Some(Cmd::FindUnused),
            None,
            Some(Cmd::ToggleUnused),
            None,
            Some(Cmd::EditTexture),
            Some(Cmd::EditScript),
        ],
    }
}

/// Einfügestelle für ein Element (Hintergrundobjekt: `item`): in das gewählte
/// Hintergrundobjekt/Formular, wenn es diese Art aufnimmt; bei gewähltem Steuerelement dahinter
/// (sonst beim nächsten passenden Vorfahren). Liefert (Elternpfad, Index; `usize::MAX` = ans Ende).
pub(super) fn insert_point(
    layout: &Element,
    path: &[edit::PathStep],
    item: bool,
) -> (ElPath, usize) {
    let mut parent = path.to_vec();
    let mut idx = usize::MAX;
    let mut first = true;
    loop {
        let el = edit::get(layout, &parent);
        // ein gewähltes Steuerelement bekommt das neue Element dahinter, nicht hinein
        let ok = el.is_some_and(|e| !(first && e.name == "control") && edit::holds(e, item));
        first = false;
        if ok {
            break;
        }
        match parent.pop() {
            Some(last) => {
                if last.item == item {
                    idx = last.idx + 1;
                } else {
                    idx = usize::MAX;
                }
            }
            None => break,
        }
    }
    (parent, idx)
}

/// Tastenkürzel zur Anzeige.
pub fn shortcut(c: Cmd) -> &'static str {
    match c {
        Cmd::Open => "Strg+O",
        Cmd::Save => "Strg+S",
        Cmd::SaveAs => "Strg+Umschalt+S",
        Cmd::ExportAcs5 => "",
        Cmd::Quit => "Strg+Q",
        Cmd::Undo => "Strg+Z",
        Cmd::Redo => "Strg+Y",
        Cmd::NewElement => "Einfg",
        Cmd::Duplicate => "Strg+D",
        Cmd::Rename => "F2",
        Cmd::Delete => "Entf",
        Cmd::MoveUp => "Alt+Hoch",
        Cmd::MoveDown => "Alt+Runter",
        Cmd::Outdent => "Alt+Links",
        Cmd::Indent => "Alt+Rechts",
        Cmd::NewForm => "Strg+Umschalt+N",
        Cmd::DeleteForm => "Entf",
        Cmd::Import => "Strg+I",
        Cmd::Export => "Strg+E",
        Cmd::ExportAll => "Strg+Umschalt+E",
        Cmd::ResRename => "F2",
        Cmd::ResDelete => "Entf",
        Cmd::EditTexture | Cmd::EditScript => "Strg+T",
        Cmd::NewHandler => "Strg+H",
        Cmd::NewSkin => "Strg+N",
        Cmd::Copy => "Strg+C",
        Cmd::Cut => "Strg+X",
        Cmd::Paste => "Strg+V",
        Cmd::ToggleGrid => "Strg+G",
        Cmd::CloneForm | Cmd::Align(_) => "",
        Cmd::ExportOriginal | Cmd::Replace | Cmd::FindUnused | Cmd::ToggleUnused => "",
    }
}

const MENU_W: i32 = 300;
const SEP_H: i32 = 7;

impl Editor {
    // ---------- Auswahl über Änderungen hinweg ----------

    pub(super) fn sel_key(&self) -> Option<(String, Option<ElPath>)> {
        self.selected.and_then(|k| self.tree_key(k))
    }

    /// Nach einer Änderung von `skin`: Modell neu aufbauen, Auswahl wiederherstellen (sonst der
    /// nächste Vorfahre, sonst das Formular, sonst der erste Eintrag).
    pub(super) fn after_change(&mut self, select: Option<(String, Option<ElPath>)>) {
        let res_key = self.res_key();
        let Some(m) = &mut self.model else { return };
        m.rebuild();
        // (Textur-Editor gleicht sich beim nächsten Ereignis ab)
        let mut found = None;
        if let Some((form, path)) = &select {
            let mut p = path.clone();
            loop {
                if let Some(k) = m.entry_by_path(form, p.as_deref()) {
                    found = Some(k);
                    break;
                }
                match p {
                    Some(mut v) if !v.is_empty() => {
                        v.pop();
                        p = if v.is_empty() { None } else { Some(v) };
                    }
                    _ => break,
                }
            }
        }
        let found = found.or_else(|| (!m.tree.is_empty()).then_some(0));
        let n_res = m.resources.len();
        self.selected = found;
        if self.res_selected.is_some_and(|r| r >= n_res) {
            self.res_selected = (n_res > 0).then_some(0);
        }
        if let Some(k) = found {
            self.expand_to(k);
            self.reveal_selected();
        }
        // gewählte Ressource nach Art und Namen wiederfinden
        if let Some((g, name)) = res_key {
            self.select_res(g, &name);
        }
    }

    /// Schritt ausführen.
    pub(super) fn push(&mut self, step: Step, select: Option<(String, Option<ElPath>)>) {
        let Some(m) = &mut self.model else { return };
        self.history.push(&mut m.skin, step);
        self.multi.clear();
        self.info = None;
        self.message = None;
        self.after_change(select);
    }

    /// Änderung des Layouts von Formular `fi` als Ressourcen-Änderung.
    pub(super) fn layout_change(&self, fi: usize, layout: &Element) -> Result<Change, String> {
        let m = self.model.as_ref().ok_or("")?;
        let f = &m.forms[fi];
        let old = m.skin.resources[f.res].clone();
        let data = edit::write_doc(f.enc, layout)?;
        Ok(Change {
            index: f.res,
            before: Some(old.clone()),
            after: Some(Resource { data, ..old }),
        })
    }

    /// Gewählter Baumeintrag als (Formular, Pfad, Layout-Kopie).
    pub(super) fn selection(&self) -> Option<(usize, Option<ElPath>, Element)> {
        let m = self.model.as_ref()?;
        let e = m.tree.get(self.selected?)?;
        Some((e.form, e.path.clone(), m.forms[e.form].layout.clone()))
    }

    pub(super) fn form_name(&self, fi: usize) -> String {
        self.model
            .as_ref()
            .map(|m| m.forms[fi].name.clone())
            .unwrap_or_default()
    }

    // ---------- Befehle ----------

    /// Ist der Befehl gerade möglich?
    pub(super) fn enabled(&self, c: Cmd) -> bool {
        let has = self.model.is_some();
        let sel = self
            .selected
            .and_then(|s| self.model.as_ref()?.tree.get(s))
            .filter(|_| self.tab == Tab::Tree);
        let el = sel.is_some_and(|e| !e.is_form());
        match c {
            Cmd::Open | Cmd::Quit | Cmd::NewSkin => true,
            Cmd::Copy | Cmd::Cut => self.tab == Tab::Tree && (el || !self.multi.is_empty()),
            Cmd::Paste => sel.is_some(),
            Cmd::CloneForm => sel.is_some(),
            Cmd::ToggleGrid => true,
            Cmd::Align(a) => {
                let need = if matches!(a, Align::DistributeH | Align::DistributeV) {
                    3
                } else {
                    2
                };
                self.tab == Tab::Tree && self.selected_paths().len() >= need
            }
            Cmd::Save | Cmd::SaveAs | Cmd::ExportAcs5 | Cmd::NewForm => has,
            Cmd::Undo => self.history.undo_label().is_some(),
            Cmd::Redo => self.history.redo_label().is_some(),
            Cmd::NewElement => sel.is_some(),
            Cmd::Duplicate
            | Cmd::Rename
            | Cmd::Delete
            | Cmd::MoveUp
            | Cmd::MoveDown
            | Cmd::Outdent
            | Cmd::Indent => el,
            Cmd::DeleteForm => sel.is_some(),
            Cmd::Import | Cmd::ExportAll | Cmd::FindUnused | Cmd::ToggleUnused => has,
            Cmd::EditTexture => {
                self.tex.is_some()
                    || self.tex_possible()
                    || self.script.is_some()
                    || self.script_possible()
            }
            Cmd::EditScript => self.script.is_some() || self.script_possible(),
            Cmd::NewHandler => sel.is_some(),
            Cmd::Export | Cmd::ResRename | Cmd::ResDelete => self.current_res().is_some(),
            Cmd::Replace => self.current_res().is_some_and(|i| {
                self.model.as_ref().is_some_and(|m| {
                    !matches!(
                        m.skin.resources[i].kind,
                        jam_skin_format::ResourceKind::ImageSet
                            | jam_skin_format::ResourceKind::Language
                            | jam_skin_format::ResourceKind::Unknown(_)
                            | jam_skin_format::ResourceKind::Unclassified
                    )
                })
            }),
            Cmd::ExportOriginal => self.current_res().is_some_and(|i| {
                self.model.as_ref().is_some_and(|m| {
                    matches!(
                        m.skin.resources[i].kind,
                        jam_skin_format::ResourceKind::Image
                            | jam_skin_format::ResourceKind::Bitmap
                    )
                })
            }),
        }
    }

    /// Beschriftung eines Menüeintrags.
    pub(super) fn cmd_label(&self, c: Cmd) -> String {
        match c {
            Cmd::ToggleUnused => format!(
                "{} {}",
                if self.res_unused_only { "[x]" } else { "[ ]" },
                tr("cmd.toggle_unused")
            ),
            Cmd::ToggleGrid => format!(
                "{} {}",
                if self.grid { "[x]" } else { "[ ]" },
                tr("cmd.grid")
            ),
            Cmd::Undo => match self.history.undo_label() {
                Some(l) => trf("cmd.undo_step", &[("step", l)]),
                None => tr("cmd.undo").to_owned(),
            },
            Cmd::Redo => match self.history.redo_label() {
                Some(l) => trf("cmd.redo_step", &[("step", l)]),
                None => tr("cmd.redo").to_owned(),
            },
            _ => tr(match c {
                Cmd::Open => "cmd.open",
                Cmd::Save => "cmd.save",
                Cmd::SaveAs => "cmd.save_as",
                Cmd::ExportAcs5 => "cmd.export_acs5",
                Cmd::Quit => "cmd.quit",
                Cmd::NewElement => "cmd.new_element",
                Cmd::Duplicate => "cmd.duplicate",
                Cmd::Rename => "cmd.rename",
                Cmd::Delete => "cmd.delete",
                Cmd::MoveUp => "cmd.move_up",
                Cmd::MoveDown => "cmd.move_down",
                Cmd::Outdent => "cmd.outdent",
                Cmd::Indent => "cmd.indent",
                Cmd::NewForm => "cmd.new_form",
                Cmd::DeleteForm => "cmd.delete_form",
                Cmd::Import => "cmd.import",
                Cmd::Export => "cmd.export",
                Cmd::ExportOriginal => "cmd.export_original",
                Cmd::ExportAll => "cmd.export_all",
                Cmd::Replace => "cmd.replace",
                Cmd::ResRename => "cmd.res_rename",
                Cmd::ResDelete => "cmd.res_delete",
                Cmd::FindUnused => "cmd.find_unused",
                Cmd::EditTexture => {
                    if self.tex.is_some() {
                        "cmd.close_texture"
                    } else {
                        "cmd.edit_texture"
                    }
                }
                Cmd::EditScript => {
                    if self.script.is_some() {
                        "cmd.close_script"
                    } else {
                        "cmd.edit_script"
                    }
                }
                Cmd::NewHandler => "cmd.new_handler",
                Cmd::NewSkin => "cmd.new_skin",
                Cmd::Copy => "cmd.copy",
                Cmd::Cut => "cmd.cut",
                Cmd::Paste => "cmd.paste",
                Cmd::CloneForm => "cmd.clone_form",
                Cmd::Align(a) => match a {
                    Align::Left => "cmd.align_left",
                    Align::Right => "cmd.align_right",
                    Align::Top => "cmd.align_top",
                    Align::Bottom => "cmd.align_bottom",
                    Align::HCenter => "cmd.align_hcenter",
                    Align::VCenter => "cmd.align_vcenter",
                    Align::DistributeH => "cmd.distribute_h",
                    Align::DistributeV => "cmd.distribute_v",
                },
                Cmd::Undo | Cmd::Redo | Cmd::ToggleUnused | Cmd::ToggleGrid => unreachable!(),
            })
            .to_owned(),
        }
    }

    /// Befehl ausführen.
    pub fn run(&mut self, c: Cmd) -> Reaction {
        self.menu = None;
        if !self.enabled(c) {
            return redraw();
        }
        if !matches!(c, Cmd::Quit | Cmd::Open | Cmd::NewSkin) {
            self.close_editor(true);
        }
        match c {
            Cmd::Open => return self.guarded(After::OpenDialog),
            Cmd::Quit => return self.guarded(After::Close),
            Cmd::Save => return self.save(None),
            Cmd::SaveAs => self.start_save_chooser(None),
            Cmd::ExportAcs5 => self.start_export_acs5_chooser(),
            Cmd::Undo => self.undo(),
            Cmd::Redo => self.redo(),
            Cmd::NewElement => {
                self.modal = Some(Modal::NewElement { sel: 0, scroll: 0 });
            }
            Cmd::Duplicate => self.duplicate(),
            Cmd::Rename => {
                if let Some(k) = self.selected {
                    let name = self
                        .model
                        .as_ref()
                        .map(|m| m.tree[k].name.clone())
                        .unwrap_or_default();
                    self.modal = Some(Modal::Prompt {
                        purpose: PromptFor::Rename(k),
                        text: name,
                        error: None,
                    });
                }
            }
            Cmd::Delete => self.delete(),
            Cmd::MoveUp => self.structure(tr("step.move"), |l, p| edit::move_sibling(l, p, -1)),
            Cmd::MoveDown => self.structure(tr("step.move"), |l, p| edit::move_sibling(l, p, 1)),
            Cmd::Outdent => self.structure(tr("step.move"), edit::outdent),
            Cmd::Indent => self.structure(tr("step.move"), edit::indent),
            Cmd::NewForm => {
                self.modal = Some(Modal::Prompt {
                    purpose: PromptFor::NewForm,
                    text: String::new(),
                    error: None,
                });
            }
            Cmd::DeleteForm => {
                if let Some(fi) = self.current_form() {
                    self.delete_form(fi);
                }
            }
            Cmd::Import
            | Cmd::Export
            | Cmd::ExportOriginal
            | Cmd::ExportAll
            | Cmd::Replace
            | Cmd::ResRename
            | Cmd::ResDelete
            | Cmd::FindUnused
            | Cmd::ToggleUnused => self.run_res(c),
            Cmd::EditTexture if self.script.is_some() => self.close_script(),
            Cmd::EditTexture if self.script_possible() => self.open_script(),
            Cmd::EditTexture => self.toggle_tex(),
            Cmd::EditScript if self.script.is_some() => self.close_script(),
            Cmd::EditScript => self.open_script(),
            Cmd::NewHandler => self.new_handler(),
            Cmd::NewSkin => return self.guarded(After::NewSkin),
            Cmd::Copy => {
                self.copy();
            }
            Cmd::Cut => self.cut(),
            Cmd::Paste => self.paste(),
            Cmd::CloneForm => self.ask_clone_form(),
            Cmd::ToggleGrid => self.grid = !self.grid,
            Cmd::Align(a) => self.align_selection(a),
        }
        redraw()
    }

    fn undo(&mut self) {
        let sel = self.sel_key();
        let Some(m) = &mut self.model else { return };
        if let Some(l) = self.history.undo(&mut m.skin) {
            self.after_change(sel);
            self.info = Some(trf("info.undone", &[("step", &l)]));
        }
    }

    fn redo(&mut self) {
        let sel = self.sel_key();
        let Some(m) = &mut self.model else { return };
        if let Some(l) = self.history.redo(&mut m.skin) {
            self.after_change(sel);
            self.info = Some(trf("info.redone", &[("step", &l)]));
        }
    }

    // ---------- Speichern ----------

    /// Speichern: ACS5-Datei an ihren Ort; ältere Formate immer als neue `.acs5` (Hinweis).
    pub(super) fn save(&mut self, then: Option<After>) -> Reaction {
        let Some(m) = &self.model else {
            return Reaction::default();
        };
        // Skripte mit Fehlern: nur nach Rückfrage (es bleibt der zuletzt gültige Baum)
        if !std::mem::take(&mut self.save_with_errors) {
            let errs = crate::script::errors(&m.skin, &self.history);
            if let Some((first, _)) = errs.first() {
                let lines = errs
                    .iter()
                    .map(|(n, e)| format!("! {n} {}:{}: {}", e.line, e.column, e.message))
                    .collect();
                self.modal = Some(Modal::Ask {
                    purpose: super::AskFor::SaveWithErrors(then, first.clone()),
                    title: tr("dlg.script_errors").to_owned(),
                    lines,
                    sel: 1,
                });
                return redraw();
            }
        }
        if matches!(
            m.format,
            ContainerFormat::Acs5 | ContainerFormat::Jamps { .. }
        ) && !m.untitled
        {
            let p = m.path.clone();
            if self.write_to(&p).is_ok() {
                if let Some(then) = then {
                    return self.proceed(then);
                }
            }
            return redraw();
        }
        self.info = Some(trf("info.save_new", &[("format", &m.format.to_string())]));
        self.start_save_chooser(then);
        redraw()
    }

    /// Nach `path` schreiben (Temp-Datei, Umbenennen): J1 `.jamps` mit allen Erweiterungen,
    /// sonst ACS5 – streng kompatibel, also ohne Elemente und Ressourcen optionaler
    /// Erweiterungen (Meldung mit der Liste); mit erforderlichen Erweiterungen nicht möglich.
    pub fn write_to(&mut self, path: &Path) -> Result<(), String> {
        let Some(m) = &mut self.model else {
            return Err(String::new());
        };
        let jamps = is_jamps_path(path);
        let mut stripped = jam_skin_format::jamps::Stripped::default();
        let res = if jamps {
            write_jamps(&m.skin, &random_key()).map_err(|e| e.to_string())
        } else {
            match jam_skin_format::jamps::strip_for_acs5(&m.skin) {
                Ok(jam_skin_format::jamps::Acs5Export::Ready(s, st)) => {
                    stripped = st;
                    write_acs5(&s, &random_key()).map_err(|e| e.to_string())
                }
                Ok(jam_skin_format::jamps::Acs5Export::Blocked(list)) => {
                    Err(trf("err.export_required", &[("list", &list.join(", "))]))
                }
                Err(e) => Err(e.to_string()),
            }
        }
        .and_then(|o| write_atomic(path, &o.data).map_err(|e| e.to_string()));
        match res {
            Ok(()) => {
                m.path = path.to_owned();
                m.format = if jamps {
                    ContainerFormat::Jamps {
                        version: jam_skin_format::jamps::JAMPS_VERSION,
                    }
                } else {
                    ContainerFormat::Acs5
                };
                m.untitled = false;
                self.history.mark_saved();
                self.message = None;
                self.info = Some(trf("info.saved", &[("file", &path.display().to_string())]));
                self.report_stripped(&stripped);
                Ok(())
            }
            Err(e) => {
                let msg = trf(
                    "err.save",
                    &[("file", &path.display().to_string()), ("error", &e)],
                );
                self.message = Some(msg.clone());
                Err(msg)
            }
        }
    }

    /// J1: Kopie als ACS5 nach `path` (`jamps-format.md` §5): entfernt Elemente und
    /// Ressourcen optionaler Erweiterungen und listet sie; mit erforderlichen Erweiterungen
    /// eine Meldung mit den betroffenen Elementen, nichts geschrieben. Datei und Zustand des
    /// geöffneten Skins bleiben.
    pub fn export_acs5_to(&mut self, path: &Path) -> Result<(), String> {
        let Some(m) = &self.model else {
            return Err(String::new());
        };
        let res = match jam_skin_format::jamps::strip_for_acs5(&m.skin) {
            Ok(jam_skin_format::jamps::Acs5Export::Ready(s, st)) => write_acs5(&s, &random_key())
                .map_err(|e| e.to_string())
                .and_then(|o| write_atomic(path, &o.data).map_err(|e| e.to_string()))
                .map(|()| st),
            Ok(jam_skin_format::jamps::Acs5Export::Blocked(list)) => {
                self.modal = Some(Modal::Report {
                    title: tr("dlg.export_blocked").to_owned(),
                    lines: list,
                    scroll: 0,
                });
                return Err(tr("dlg.export_blocked").to_owned());
            }
            Err(e) => Err(e.to_string()),
        };
        match res {
            Ok(st) => {
                self.info = Some(trf(
                    "info.exported_acs5",
                    &[("file", &path.display().to_string())],
                ));
                self.report_stripped(&st);
                Ok(())
            }
            Err(e) => {
                let msg = trf(
                    "err.save",
                    &[("file", &path.display().to_string()), ("error", &e)],
                );
                self.message = Some(msg.clone());
                Err(msg)
            }
        }
    }

    /// Meldung mit den beim ACS5-Schreiben entfernten Erweiterungen.
    fn report_stripped(&mut self, st: &jam_skin_format::jamps::Stripped) {
        if st.is_empty() {
            return;
        }
        let mut lines = st.elements.clone();
        lines.extend(
            st.resources
                .iter()
                .map(|r| trf("dlg.stripped_res", &[("name", r)])),
        );
        self.modal = Some(Modal::Report {
            title: tr("dlg.stripped").to_owned(),
            lines,
            scroll: 0,
        });
    }

    // ---------- Editor ----------

    /// Editor für die gewählte Zeile öffnen.
    pub(super) fn open_editor(&mut self) {
        let Some(row) = self.selected_row() else {
            return;
        };
        let (Some(kind), Some(key)) = (row.edit.clone(), row.key.clone()) else {
            self.info = Some(trf("info.readonly", &[("name", &row.name)]));
            return;
        };
        if super::texedit::tex_key_kind(&key).is_some() {
            self.history.seal();
            let ed = FieldEditor::open(
                kind,
                key,
                &row.name,
                row.value.as_deref(),
                None,
                None,
                &[],
                false,
                self.history.undo_len(),
            );
            self.editor = Some(ed);
            self.focus = super::Focus::Edit;
            return;
        }
        let Some(m) = &self.model else { return };
        let Some(el) = self.selected.and_then(|k| m.element(k)) else {
            return;
        };
        let current = edit::get_value(el, &key);
        let default = match &row.default {
            Dflt::Known {
                text,
                ocr: false,
                comparable: true,
            } if !text.is_empty() => Some(text.clone()),
            _ => None,
        };
        let prop = edit::find_prop(el, &key.names);
        let resources: Vec<String> = match kind {
            EditKind::Resource(rk) => m
                .skin
                .resources
                .iter()
                .filter(|r| match rk {
                    ResKind::Image => {
                        matches!(r.kind, ResourceKind::Image | ResourceKind::ImageSet)
                    }
                    ResKind::Script => false,
                })
                .map(|r| r.name.clone())
                .chain(match rk {
                    ResKind::Script => crate::script::handlers(&m.skin),
                    ResKind::Image => Vec::new(),
                })
                .collect(),
            _ => Vec::new(),
        };
        self.history.seal();
        let label = row.name.clone();
        let ed = FieldEditor::open(
            kind,
            key,
            &label,
            current.as_deref(),
            default.as_deref(),
            prop,
            &resources,
            row.resettable,
            self.history.undo_len(),
        );
        self.editor = Some(ed);
        self.focus = super::Focus::Edit;
    }

    /// Kennung zum Zusammenfassen der Eingaben in dieses Feld.
    fn merge_key(&self, key: &PropKey) -> String {
        if super::texedit::tex_key_kind(key).is_some() {
            return format!(
                "tex|{}|{}",
                self.tex_res().unwrap_or(0),
                key.names.get(1).map_or("", String::as_str)
            );
        }
        if edit::binding_index(key).is_some() {
            // neue Bindung bekommt beim ersten Übernehmen einen Index: gleiche Kennung
            return format!(
                "{:?}|binding|{}",
                self.sel_key(),
                self.editor.as_ref().map_or(0, |e| e.base)
            );
        }
        format!("{:?}|{key:?}", self.sel_key())
    }

    /// Eingabe im Editor geändert: prüfen und (außer Namen) sofort übernehmen.
    pub(super) fn editor_changed(&mut self) {
        let Some(ed) = &mut self.editor else { return };
        let Some(out) = ed.validate() else { return };
        if ed.kind == EditKind::Name {
            return;
        }
        let (key, compact, label) = (ed.key.clone(), ed.compact, ed.label.clone());
        if super::texedit::tex_key_kind(&key).is_some() {
            let res = match out {
                Output::Set(v) => self.apply_tex(&key, &v, &label),
                _ => Ok(()),
            };
            if let Some(ed) = &mut self.editor {
                ed.error = res.err();
            }
            return;
        }
        if let Err(e) = self.apply_output(&key, out, compact, &label) {
            if let Some(ed) = &mut self.editor {
                ed.error = Some(e);
            }
        }
    }

    /// Ergebnis eines Editors in das gewählte Element schreiben (zusammengefasst je Feld).
    fn apply_output(
        &mut self,
        key: &PropKey,
        out: Output,
        compact: bool,
        label: &str,
    ) -> Result<(), String> {
        let (fi, path, mut layout) = self.selection().ok_or("")?;
        let el = match &path {
            Some(p) => edit::get_mut(&mut layout, p),
            None => Some(&mut layout),
        }
        .ok_or("")?;
        let mut new_key = None;
        match out {
            Output::Set(v) => edit::set_value(el, key, Some(&v)),
            Output::Remove => edit::set_value(el, key, None),
            Output::Font(f) => editors::write_font(el, &key.names, &f, compact),
            Output::Binding(v) => {
                let idx = edit::binding_index(key).flatten();
                let at = edit::set_binding(el, idx, Some(&v));
                if idx.is_none() {
                    new_key = at.map(|i| edit::binding_key(Some(i)));
                }
            }
        }
        if self
            .model
            .as_ref()
            .is_some_and(|m| m.forms[fi].layout == layout)
        {
            return Ok(());
        }
        let ch = self.layout_change(fi, &layout)?;
        let merge = self.merge_key(key);
        let sel = self.sel_key();
        self.push(
            Step::new(trf("step.set", &[("name", label)]), vec![ch]).merging(merge),
            sel,
        );
        if let (Some(k), Some(ed)) = (new_key, &mut self.editor) {
            ed.key = k;
        }
        Ok(())
    }

    /// Editor schließen: übernehmen (Namen jetzt umbenennen) oder abbrechen (Eingaben dieses
    /// Felds zurücknehmen).
    pub(super) fn close_editor(&mut self, commit: bool) {
        let Some(ed) = self.editor.take() else { return };
        if self.focus == Focus::Edit {
            self.focus = Focus::Inspector;
        }
        if commit {
            if ed.kind == EditKind::Name {
                if let (Ok(Output::Set(new)), Some(k)) = (ed.output(), self.selected) {
                    if let Err(e) = self.rename(k, &new) {
                        self.message = Some(e);
                    }
                }
            }
            self.history.seal();
            return;
        }
        let merge = self.merge_key(&ed.key);
        let mut reverted = false;
        while self.history.undo_len() > ed.base
            && self
                .history
                .top()
                .is_some_and(|t| t.merge.as_deref() == Some(&merge))
        {
            let Some(m) = &mut self.model else { break };
            self.history.revert_top(&mut m.skin);
            reverted = true;
        }
        self.history.seal();
        if reverted {
            let sel = self.sel_key();
            self.after_change(sel);
        }
    }

    /// Gewählte Zeile auf die Vorgabe zurücksetzen (Wert entfernen).
    pub(super) fn reset_selected_row(&mut self) {
        let Some(row) = self.selected_row() else {
            return;
        };
        let Some(key) = row.key.clone().filter(|_| row.resettable) else {
            self.info = Some(trf("info.no_reset", &[("name", &row.name)]));
            return;
        };
        self.close_editor(true);
        let Some((fi, path, mut layout)) = self.selection() else {
            return;
        };
        let Some(el) = (match &path {
            Some(p) => edit::get_mut(&mut layout, p),
            None => Some(&mut layout),
        }) else {
            return;
        };
        if row.edit == Some(EditKind::Font) {
            edit::remove_prop(el, &key.names);
        } else if let Some(idx) = edit::binding_index(&key) {
            edit::set_binding(el, idx, None);
        } else {
            edit::set_value(el, &key, None);
        }
        if let Ok(ch) = self.layout_change(fi, &layout) {
            let sel = self.sel_key();
            self.push(
                Step::new(trf("step.reset", &[("name", &row.name)]), vec![ch]),
                sel,
            );
        }
    }

    // ---------- Struktur ----------

    /// Element umbenennen (eindeutig im Formular; Bindungen auf den Namen nachziehen).
    pub(super) fn rename(&mut self, k: usize, new: &str) -> Result<(), String> {
        edit::valid_name(new).map_err(|e| tr(e).to_owned())?;
        let m = self.model.as_ref().ok_or("")?;
        let e = m.tree.get(k).ok_or("")?.clone();
        let path = e
            .path
            .clone()
            .ok_or_else(|| tr("err.rename_form").to_owned())?;
        let old = e.name.clone();
        if old == new {
            return Ok(());
        }
        let mut layout = m.forms[e.form].layout.clone();
        let taken: Vec<String> = edit::names_in(&layout)
            .into_iter()
            .filter(|n| !n.eq_ignore_ascii_case(&old))
            .collect();
        if taken.iter().any(|t| t.eq_ignore_ascii_case(new)) {
            return Err(trf("err.name_taken", &[("name", new)]));
        }
        let el = edit::get_mut(&mut layout, &path).ok_or("")?;
        edit::set_value(
            el,
            &PropKey {
                names: Vec::new(),
                attr: "name".into(),
            },
            Some(new),
        );
        if !old.is_empty() {
            edit::rename_refs(&mut layout, &old, new);
        }
        let ch = self.layout_change(e.form, &layout)?;
        let sel = Some((self.form_name(e.form), Some(path)));
        self.push(
            Step::new(trf("step.rename", &[("old", &old), ("new", new)]), vec![ch]),
            sel,
        );
        self.offer_script_rename(&old, new);
        Ok(())
    }

    /// Nach dem Umbenennen eines Elements: Fundstellen in Skripten anbieten (Liste, Bestätigung).
    pub(super) fn offer_script_rename(&mut self, old: &str, new: &str) {
        if old.is_empty() {
            return;
        }
        let Some(m) = &self.model else { return };
        let (places, changes, texts) =
            crate::script::rename_in_scripts(&m.skin, &self.history, old, new);
        if places.is_empty() {
            return;
        }
        let mut step = Step::new(
            trf("step.script_rename", &[("old", old), ("new", new)]),
            changes,
        );
        step.texts = texts;
        self.modal = Some(Modal::Ask {
            purpose: super::AskFor::ScriptRename(Box::new(step)),
            title: trf(
                "dlg.script_rename",
                &[("old", old), ("new", new), ("n", &places.len().to_string())],
            ),
            lines: places
                .iter()
                .map(crate::script::ScriptPlace::label)
                .collect(),
            sel: 0,
        });
    }

    /// Strg+H: Handler für das gewählte Ereignis anlegen (Gerüst nach `skin-script-runtime.md`
    /// §2) bzw. für ein Formular das Formularskript; danach im Skript-Editor öffnen.
    pub(super) fn new_handler(&mut self) {
        let Some((fi, path, mut layout)) = self.selection() else {
            return;
        };
        let m = self.model.as_ref().expect("Modell");
        let form = self.form_name(fi);
        let row = self
            .selected_row()
            .filter(|r| r.kind == crate::inspect::Kind::Event);
        let Some(path) = path.filter(|_| row.is_some() || self.selected_is_control()) else {
            // Formular: Formularskript (runtime §2.1)
            if m.skin
                .resources
                .iter()
                .any(|r| r.kind == ResourceKind::Script && r.name.eq_ignore_ascii_case(&form))
            {
                self.open_script_named(&form);
                return;
            }
            let src = crate::script::skeleton_form(&form);
            let data = jam_skin_format::script::source::compile_fsxml(&src).unwrap_or_default();
            let step = Step::new(
                trf("step.new_handler", &[("name", &form)]),
                vec![Change {
                    index: m.skin.resources.len(),
                    before: None,
                    after: Some(Resource {
                        kind: ResourceKind::Script,
                        name: form.clone(),
                        data,
                    }),
                }],
            )
            .text(crate::script::text_key(&form), None, Some(src));
            let sel = self.sel_key();
            self.push(step, sel);
            self.open_script_named(&form);
            return;
        };
        let event = row.map_or_else(|| "OnClick".to_owned(), |r| r.name.clone());
        let Some(el) = edit::get(&layout, &path) else {
            return;
        };
        let elname = el.get_attr("name").unwrap_or("Element").to_owned();
        let name = crate::res::unique_name(
            &m.skin,
            ResourceKind::Script,
            &format!("{elname}_{event}"),
            &[],
        );
        let src = crate::script::skeleton_event(&elname, &event);
        let data = jam_skin_format::script::source::compile_fsxml(&src).unwrap_or_default();
        let Some(el) = edit::get_mut(&mut layout, &path) else {
            return;
        };
        edit::set_value(el, &PropKey::value(&event), Some(&name));
        let Ok(lc) = self.layout_change(fi, &layout) else {
            return;
        };
        let insert = Change {
            index: m.skin.resources.len(),
            before: None,
            after: Some(Resource {
                kind: ResourceKind::Script,
                name: name.clone(),
                data,
            }),
        };
        let step = Step::new(
            trf("step.new_handler", &[("name", &name)]),
            vec![lc, insert],
        )
        .text(crate::script::text_key(&name), None, Some(src));
        let sel = Some((form, Some(path)));
        self.push(step, sel);
        self.info = Some(trf("info.handler", &[("event", &event), ("name", &name)]));
        self.open_script_named(&name);
    }

    /// Ist ein Steuerelement (kein Formular) gewählt?
    fn selected_is_control(&self) -> bool {
        self.selected
            .and_then(|s| self.model.as_ref()?.tree.get(s))
            .is_some_and(|e| !e.is_form())
    }

    /// Element der Klasse anlegen: in das gewählte Hintergrundobjekt/Formular, wenn es diese Art
    /// aufnimmt; bei gewähltem Steuerelement dahinter (sonst beim nächsten passenden Vorfahren).
    pub(super) fn new_element(&mut self, class: &str) {
        let Some((fi, path, mut layout)) = self.selection() else {
            return;
        };
        let item = edit::is_item_class(class);
        let (parent, idx) = insert_point(&layout, &path.unwrap_or_default(), item);
        let name = edit::unique_name(class, &edit::names_in(&layout));
        let Some(new_path) =
            edit::insert(&mut layout, &parent, idx, edit::new_element(class, &name))
        else {
            self.info = Some(tr("info.not_possible").to_owned());
            return;
        };
        if let Ok(ch) = self.layout_change(fi, &layout) {
            let sel = Some((self.form_name(fi), Some(new_path)));
            self.push(
                Step::new(trf("step.new", &[("name", &name)]), vec![ch]),
                sel,
            );
        }
    }

    fn duplicate(&mut self) {
        let Some((fi, Some(path), mut layout)) = self.selection() else {
            return;
        };
        let Some(mut el) = edit::get(&layout, &path).cloned() else {
            return;
        };
        let old = el.get_attr("name").unwrap_or("").to_owned();
        let mut taken = edit::names_in(&layout);
        edit::rename_all_unique(&mut el, &mut taken);
        let (last, parent) = path.split_last().expect("Element");
        let Some(np) = edit::insert(&mut layout, parent, last.idx + 1, el) else {
            return;
        };
        if let Ok(ch) = self.layout_change(fi, &layout) {
            let sel = Some((self.form_name(fi), Some(np)));
            self.push(
                Step::new(trf("step.duplicate", &[("name", &old)]), vec![ch]),
                sel,
            );
        }
    }

    fn delete(&mut self) {
        let Some((fi, Some(path), mut layout)) = self.selection() else {
            return;
        };
        let Some(el) = edit::remove(&mut layout, &path) else {
            return;
        };
        let name = el.get_attr("name").unwrap_or("").to_owned();
        if let Ok(ch) = self.layout_change(fi, &layout) {
            let parent = path[..path.len() - 1].to_vec();
            let sel = Some((self.form_name(fi), (!parent.is_empty()).then_some(parent)));
            self.push(
                Step::new(trf("step.delete", &[("name", &name)]), vec![ch]),
                sel,
            );
        }
    }

    /// Verschieben mit einer Pfad-Funktion.
    fn structure(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Element, &[edit::PathStep]) -> Option<ElPath>,
    ) {
        let label = label.to_owned();
        let Some((fi, Some(path), mut layout)) = self.selection() else {
            return;
        };
        let name = edit::get(&layout, &path)
            .and_then(|e| e.get_attr("name"))
            .unwrap_or("")
            .to_owned();
        let Some(np) = f(&mut layout, &path) else {
            self.info = Some(tr("info.not_possible").to_owned());
            return;
        };
        if let Ok(ch) = self.layout_change(fi, &layout) {
            let sel = Some((self.form_name(fi), Some(np)));
            self.push(Step::new(format!("{label}: {name}"), vec![ch]), sel);
        }
    }

    /// Ziehen im Baum beendet.
    pub(super) fn drop_move(&mut self, from: usize, target: usize, place: Place) {
        let Some(m) = &self.model else { return };
        let (Some(f), Some(t)) = (m.tree.get(from), m.tree.get(target)) else {
            return;
        };
        let (Some(fp), tp) = (f.path.clone(), t.path.clone().unwrap_or_default()) else {
            return;
        };
        let fi = f.form;
        self.selected = Some(from);
        let label = tr("step.move").to_owned();
        self.structure(&label, move |l, _| edit::move_to(l, &fp, &tp, place));
        let _ = fi;
    }

    /// Schema-Änderung: Formular `name` eintragen (`add`) bzw. austragen.
    pub(super) fn schema_change(&self, name: &str, add: bool) -> Option<Change> {
        let m = self.model.as_ref()?;
        let si = edit::schema_index(&m.skin)?;
        let old = m.skin.resources[si].clone();
        let (enc, mut root) = edit::read_doc(&old.data)?;
        let fi = match root.children.iter().position(|c| c.name == "forms") {
            Some(i) => i,
            None if add => {
                root.children.push(Element::new("forms"));
                root.children.len() - 1
            }
            None => return None,
        };
        let forms = &mut root.children[fi];
        if add {
            forms.children.push(Element::new("form").attr("name", name));
        } else {
            forms.children.retain(|c| {
                !(c.name == "form"
                    && c.get_attr("name")
                        .is_some_and(|n| n.eq_ignore_ascii_case(name)))
            });
        }
        let data = edit::write_doc(enc, &root).ok()?;
        Some(Change {
            index: si,
            before: Some(old.clone()),
            after: Some(Resource { data, ..old }),
        })
    }

    /// Formular anlegen.
    pub(super) fn new_form(&mut self, name: &str) -> Result<(), String> {
        edit::valid_name(name).map_err(|e| tr(e).to_owned())?;
        let m = self.model.as_ref().ok_or("")?;
        if m.skin
            .resources
            .iter()
            .any(|r| r.name.eq_ignore_ascii_case(name))
        {
            return Err(trf("err.name_taken", &[("name", name)]));
        }
        let layout = edit::new_form_layout("Container1");
        let data = edit::write_doc(XmlEncoding::Sxml, &layout)?;
        let mut changes: Vec<Change> = self.schema_change(name, true).into_iter().collect();
        changes.push(Change {
            index: m.skin.resources.len(),
            before: None,
            after: Some(Resource {
                kind: ResourceKind::Layout,
                name: name.to_owned(),
                data,
            }),
        });
        self.expanded.insert((name.to_owned(), None));
        self.push(
            Step::new(trf("step.new_form", &[("name", name)]), changes),
            Some((name.to_owned(), None)),
        );
        Ok(())
    }

    fn delete_form(&mut self, fi: usize) {
        let Some(m) = &self.model else { return };
        let f = &m.forms[fi];
        let name = f.name.clone();
        let mut changes: Vec<Change> = self.schema_change(&name, false).into_iter().collect();
        changes.push(Change {
            index: f.res,
            before: Some(m.skin.resources[f.res].clone()),
            after: None,
        });
        self.push(
            Step::new(trf("step.delete_form", &[("name", &name)]), changes),
            None,
        );
    }

    // ---------- Menüs ----------

    /// Rechteck des aufgeklappten Menüs und seiner Einträge.
    pub(super) fn menu_rects(&self, m: Menu) -> (Rect, Vec<(Option<Cmd>, Rect)>) {
        let a = super::Areas::of(self.size);
        let b = match m {
            Menu::File => a.menu_file,
            Menu::Edit => a.menu_edit,
            Menu::Res => a.menu_res,
            Menu::Arrange => a.menu_arrange,
        };
        let mut y = b.bottom() + 1;
        let mut out = Vec::new();
        for it in menu_items(m) {
            let h = if it.is_some() { MENU_ROW } else { SEP_H };
            out.push((it, Rect::new(b.x + 1, y, MENU_W - 2, h)));
            y += h;
        }
        (Rect::new(b.x, b.bottom(), MENU_W, y - b.bottom() + 1), out)
    }

    pub(super) fn menu_hit(&self, m: Menu, x: i32, y: i32) -> Option<Cmd> {
        let (_, items) = self.menu_rects(m);
        items
            .into_iter()
            .find(|(c, r)| c.is_some() && r.contains(x, y))
            .and_then(|(c, _)| c)
    }

    pub(super) fn menu_key(&mut self, _m: Menu, k: Option<Key>) -> Reaction {
        if k == Some(Key::Escape) {
            self.menu = None;
            return redraw();
        }
        Reaction::default()
    }
}
