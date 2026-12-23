//! Kopieren, Ausschneiden, Einfügen, Formular klonen und neuer Skin (Z6).
//!
//! Die Ablage enthält Text-XML ([`crate::clip`]); Einfügen erkennt es an seiner Wurzel und
//! funktioniert so auch zwischen zwei Editor-Fenstern bzw. Skins.

use jam_skin_format::xml::Element;
use jam_skin_format::{Resource, ResourceKind};

use super::ops::insert_point;
use super::{Editor, Modal, PromptFor};
use crate::clip::{self, Clip};
use crate::edit::{self, Change, ElPath, Step};
use crate::i18n::{tr, trf};
use crate::model::SkinModel;

impl Editor {
    /// Pfade der gewählten Elemente in Dokumentreihenfolge, ohne Nachfahren gewählter
    /// Elemente; leer, wenn nur ein Formular gewählt ist.
    fn copy_paths(&self) -> Vec<ElPath> {
        let Some(m) = &self.model else {
            return Vec::new();
        };
        let Some(fi) = self.current_form() else {
            return Vec::new();
        };
        let name = self.form_name(fi);
        let all = self.selected_paths();
        let mut out: Vec<(usize, ElPath)> = all
            .iter()
            .filter(|p| !p.is_empty())
            .filter(|p| !all.iter().any(|q| q.len() < p.len() && p.starts_with(q)))
            .filter_map(|p| Some((m.entry_by_path(&name, Some(p))?, p.clone())))
            .collect();
        out.sort_by_key(|(k, _)| *k);
        out.into_iter().map(|(_, p)| p).collect()
    }

    /// Kopieren (Strg+C): gewählte Elemente mit Teilbaum und benutzten Ressourcen.
    pub(super) fn copy(&mut self) -> bool {
        let paths = self.copy_paths();
        let (Some(m), Some(fi)) = (&self.model, self.current_form()) else {
            return false;
        };
        if paths.is_empty() {
            self.info = Some(tr("info.copy_none").to_owned());
            return false;
        }
        let layout = &m.forms[fi].layout;
        let elements: Vec<Element> = paths
            .iter()
            .filter_map(|p| edit::get(layout, p).cloned())
            .collect();
        let c = clip::collect(&m.skin, &m.forms[fi].name, elements);
        let text = clip::to_text(&c);
        let n = c.elements.len();
        self.clip.set(&text);
        self.info = Some(trf(
            "info.copied",
            &[
                ("n", &n.to_string()),
                ("res", &c.resources.len().to_string()),
            ],
        ));
        true
    }

    /// Ausschneiden (Strg+X): kopieren, dann alle gewählten Elemente in einem Schritt löschen.
    pub(super) fn cut(&mut self) {
        let paths = self.copy_paths();
        if !self.copy() {
            return;
        }
        let Some((fi, _, mut layout)) = self.selection() else {
            return;
        };
        // hinten zuerst, damit die übrigen Pfade gültig bleiben
        let mut ps = paths.clone();
        ps.sort();
        for p in ps.iter().rev() {
            edit::remove(&mut layout, p);
        }
        let info = self.info.take();
        if let Ok(ch) = self.layout_change(fi, &layout) {
            let first = &paths[0];
            let parent = first[..first.len() - 1].to_vec();
            let sel = Some((self.form_name(fi), (!parent.is_empty()).then_some(parent)));
            self.push(
                Step::new(
                    trf("step.cut", &[("n", &paths.len().to_string())]),
                    vec![ch],
                ),
                sel,
            );
        }
        self.info = info;
    }

    /// Einfügen (Strg+V) an der Stelle wie „Neues Element“.
    pub(super) fn paste(&mut self) {
        let text = self.clip.get();
        let Some(c) = clip::from_text(&text) else {
            self.info = Some(tr("info.paste_none").to_owned());
            return;
        };
        let Some((fi, path, mut layout)) = self.selection() else {
            return;
        };
        let Some(m) = &self.model else { return };
        let p = clip::prepare(&m.skin, &c, false);
        let sel_path = path.unwrap_or_default();
        let mut inserted: Vec<ElPath> = Vec::new();
        let mut last: Option<(ElPath, bool, usize)> = None;
        for el in p.elements {
            let item = el.name == "item";
            let (parent, mut idx) = insert_point(&layout, &sel_path, item);
            if let Some((lp, li, lidx)) = &last {
                if *lp == parent && *li == item {
                    idx = lidx + 1;
                }
            }
            match edit::insert(&mut layout, &parent, idx, el) {
                Some(np) => {
                    let at = np.last().map_or(0, |s| s.idx);
                    last = Some((parent, item, at));
                    inserted.push(np);
                }
                None => {
                    self.info = Some(tr("info.not_possible").to_owned());
                    return;
                }
            }
        }
        let Ok(lc) = self.layout_change(fi, &layout) else {
            return;
        };
        let mut changes = vec![lc];
        let base = m.skin.resources.len();
        for (i, r) in p.resources.iter().enumerate() {
            changes.push(Change {
                index: base + i,
                before: None,
                after: Some(r.clone()),
            });
        }
        let n = inserted.len();
        let form = self.form_name(fi);
        self.push(
            Step::new(trf("step.paste", &[("n", &n.to_string())]), changes),
            Some((form, inserted.first().cloned())),
        );
        self.multi = inserted.into_iter().skip(1).collect();
        let mut info = trf(
            "info.pasted",
            &[
                ("n", &n.to_string()),
                ("renamed", &p.renamed.len().to_string()),
                ("res", &p.resources.len().to_string()),
            ],
        );
        if !p.renamed_resources.is_empty() {
            let l: Vec<String> = p
                .renamed_resources
                .iter()
                .map(|(a, b)| format!("{a} → {b}"))
                .collect();
            info.push_str(&trf("info.pasted_res", &[("list", &l.join(", "))]));
        }
        self.info = Some(info);
    }

    /// „Formular klonen“: Namen erfragen.
    pub(super) fn ask_clone_form(&mut self) {
        let (Some(m), Some(fi)) = (&self.model, self.current_form()) else {
            return;
        };
        let base = format!("{}Kopie", m.forms[fi].name);
        let taken: Vec<String> = m.skin.resources.iter().map(|r| r.name.clone()).collect();
        let mut text = base.clone();
        let mut k = 2;
        while taken.iter().any(|t| t.eq_ignore_ascii_case(&text)) {
            text = format!("{base}{k}");
            k += 1;
        }
        self.modal = Some(Modal::Prompt {
            purpose: PromptFor::CloneForm(fi),
            text,
            error: None,
        });
    }

    /// Formular `fi` als `name` klonen: alle Elemente (eindeutige Namen, Bindungen angepasst)
    /// und Kopien der Skripte; Bilder und Schriften werden gemeinsam benutzt.
    pub(super) fn clone_form(&mut self, fi: usize, name: &str) -> Result<(), String> {
        edit::valid_name(name).map_err(|e| tr(e).to_owned())?;
        let m = self.model.as_ref().ok_or("")?;
        if m.skin
            .resources
            .iter()
            .any(|r| r.name.eq_ignore_ascii_case(name))
        {
            return Err(trf("err.name_taken", &[("name", name)]));
        }
        let f = &m.forms[fi];
        let root = f.layout.clone();
        let resources = clip::referenced(&m.skin, std::slice::from_ref(&root))
            .into_iter()
            .map(|i| m.skin.resources[i].clone())
            .collect();
        let c = Clip {
            form: f.name.clone(),
            elements: vec![root],
            resources,
        };
        let p = clip::prepare(&m.skin, &c, true);
        let layout = p.elements.into_iter().next().ok_or("")?;
        let data = edit::write_doc(f.enc, &layout)?;
        let mut changes: Vec<Change> = self.schema_change(name, true).into_iter().collect();
        let base = m.skin.resources.len();
        changes.push(Change {
            index: base,
            before: None,
            after: Some(Resource {
                kind: ResourceKind::Layout,
                name: name.to_owned(),
                data,
            }),
        });
        for (i, r) in p.resources.iter().enumerate() {
            changes.push(Change {
                index: base + 1 + i,
                before: None,
                after: Some(r.clone()),
            });
        }
        let old = f.name.clone();
        self.expanded.insert((name.to_owned(), None));
        self.push(
            Step::new(
                trf("step.clone_form", &[("name", &old), ("new", name)]),
                changes,
            ),
            Some((name.to_owned(), None)),
        );
        self.info = Some(trf(
            "info.cloned",
            &[
                ("name", &old),
                ("new", name),
                ("scripts", &p.resources.len().to_string()),
            ],
        ));
        Ok(())
    }

    /// Neuer Skin aus der eigenen Vorlage (noch ohne Datei).
    pub(super) fn new_skin(&mut self) {
        let dir = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_default();
        let path = dir.join(tr("new_skin.file"));
        match SkinModel::new_skin(&path) {
            Ok(m) => {
                self.set_model(m);
                self.info = Some(tr("info.new_skin").to_owned());
            }
            Err(e) => self.message = Some(e),
        }
    }
}
