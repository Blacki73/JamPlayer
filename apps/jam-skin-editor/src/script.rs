//! Skripte im Skin-Editor (Z5): Quelltext je Skriptressource, Übersetzen beim Bearbeiten,
//! Ereignis-Handler, Umbenennen von Elementnamen in Skripten.
//!
//! Der angezeigte Quelltext ist der eigene Text aus dem Verlauf (mit Kommentaren und eigener
//! Formatierung) oder die Rückwandlung des Syntaxbaums (`skin-script.md` §4). Jede Eingabe ist
//! ein Schritt: Lässt sich der Text übersetzen, ändert sich auch die Ressource (FSXMLBIN), sonst
//! bleibt der zuletzt gültige Baum und nur der Text ändert sich (Rückfrage 363).

use jam_skin_format::script::source::{self, SourceError};
use jam_skin_format::script::{read_fsxml, write_fsxml, Node, Program};
use jam_skin_format::xml::Element;
use jam_skin_format::{Resource, ResourceKind, Skin};

use crate::edit::{self, Change, History, Step, TextChange};

/// Schlüssel des Quelltexts im Verlauf.
pub fn text_key(name: &str) -> String {
    name.to_lowercase()
}

/// Quelltext der Skriptressource `idx`: eigener Text oder Rückwandlung des Baums.
pub fn source_of(skin: &Skin, history: &History, idx: usize) -> Result<String, String> {
    let r = skin.resources.get(idx).ok_or("")?;
    if let Some(t) = history.text(&text_key(&r.name)) {
        return Ok(t.to_owned());
    }
    let root = read_fsxml(&r.data).map_err(|e| e.to_string())?;
    source::to_source(&root)
}

/// Erster Fehler des Quelltexts (`None` = übersetzbar).
pub fn check(text: &str) -> Option<SourceError> {
    source::compile(text).err()
}

/// Schritt für den neuen Text `new` des Skripts `idx`: Text immer, Ressource nur, wenn er sich
/// übersetzen lässt und der Baum sich ändert.
pub fn edit_step(
    skin: &Skin,
    history: &History,
    idx: usize,
    new: &str,
    label: String,
) -> Option<Step> {
    let r = skin.resources.get(idx)?;
    let key = text_key(&r.name);
    let before = history.text(&key).map(str::to_owned);
    if before.as_deref() == Some(new) {
        return None;
    }
    let mut changes = Vec::new();
    if let Ok(data) = source::compile_fsxml(new) {
        if data != r.data {
            changes.push(Change {
                index: idx,
                before: Some(r.clone()),
                after: Some(Resource { data, ..r.clone() }),
            });
        }
    }
    Some(Step::new(label, changes).text(key, before, Some(new.to_owned())))
}

/// Skripte mit Fehlern unter den eigenen Texten: (Name, Fehler).
pub fn errors(skin: &Skin, history: &History) -> Vec<(String, SourceError)> {
    skin.resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Script)
        .filter_map(|r| {
            let t = history.text(&text_key(&r.name))?;
            check(t).map(|e| (r.name.clone(), e))
        })
        .collect()
}

/// Gerüst eines Ereignis-Handlers (`skin-script-runtime.md` §2: Steuerelemente,
/// `ScriptableEventHandler`).
pub fn skeleton_event(element: &str, event: &str) -> String {
    let mut s = String::from("procedure Execute(Sender, Arguments: TComponent);\nbegin\n");
    // Hinweis als Kommentar (geht beim Speichern verloren)
    s.push_str(&format!("  // {element}.{event}"));
    if ["onmousedown", "onmouseup", "onmousemove"]
        .iter()
        .any(|e| e.eq_ignore_ascii_case(event))
    {
        s.push_str(": Arguments.Get('X'), Arguments.Get('Y')");
        if !event.eq_ignore_ascii_case("onmousemove") {
            s.push_str(", Arguments.Get('Button')");
        }
    }
    s.push_str("\nend;\n");
    s
}

/// Gerüst eines Formularskripts (runtime §2.1: einmal beim Laden, `EventData` = Formular).
pub fn skeleton_form(form: &str) -> String {
    format!(
        "procedure Execute(EventData: TComponent);\nbegin\n  // läuft einmal beim Laden von {form}\nend;\n"
    )
}

/// Hat das Skript einen Einstieg `Execute(Sender, Arguments)` (zwei Parameter)?
pub fn is_event_handler(data: &[u8]) -> bool {
    read_fsxml(data)
        .ok()
        .and_then(|n| Program::from_node(&n).ok())
        .and_then(|p| {
            p.entry_point()
                .map(|r| r.params.iter().map(|g| g.group.names.len()).sum::<usize>() == 2)
        })
        .unwrap_or(false)
}

/// Mögliche Handler für Ereignisse: Skripte mit `Execute(Sender, Arguments)` und Provider der
/// Klasse `ScriptableEventHandler` aus dem Schema (Engine: `fire_event`, Rückfrage 81).
pub fn handlers(skin: &Skin) -> Vec<String> {
    let mut out: Vec<String> = skin
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Script && is_event_handler(&r.data))
        .map(|r| r.name.clone())
        .collect();
    if let Some((_, schema)) =
        edit::schema_index(skin).and_then(|i| edit::read_doc(&skin.resources[i].data))
    {
        for p in providers(&schema) {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(&p)) {
                out.push(p);
            }
        }
    }
    out
}

fn providers(schema: &Element) -> Vec<String> {
    let mut out = Vec::new();
    for ps in schema
        .children
        .iter()
        .filter(|c| c.name.eq_ignore_ascii_case("providers"))
    {
        for p in &ps.children {
            if p.get_attr("class")
                .is_some_and(|c| c.eq_ignore_ascii_case("ScriptableEventHandler"))
            {
                if let Some(n) = p.get_attr("name") {
                    out.push(n.to_owned());
                }
            }
        }
    }
    out
}

/// Fundstelle eines Elementnamens in einem Skript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptPlace {
    pub script: String,
    pub line: u32,
    pub column: u32,
    /// Zeichenkette (`true`) oder Bezeichner am Anfang eines Designators
    pub literal: bool,
}

impl ScriptPlace {
    pub fn label(&self) -> String {
        let what = if self.literal { "'…'" } else { "Bezeichner" };
        format!("{} {}:{} ({what})", self.script, self.line, self.column)
    }
}

/// Zeichenkette `'name'` (Pascal-Schreibweise).
fn quoted(name: &str) -> String {
    format!("'{}'", name.replace('\'', "''"))
}

/// Ersetzt im Knotenbaum Zeichenketten gleich `old` und Bezeichner am Anfang von Designatoren
/// gleich `old` (ohne Groß-/Kleinschreibung); liefert die Fundstellen (Positionen aus dem Baum).
fn rename_tree(n: &mut Node, old: &str, new: &str, places: &mut Vec<(u32, u32, bool)>) {
    let pos = |n: &Node| n.pos().map_or((0, 0), |p| (p.line, p.column));
    if n.name == "string" {
        let hit = n
            .text()
            .and_then(jam_skin_format::script::source::string_value)
            .is_some_and(|v| v.eq_ignore_ascii_case(old));
        if hit {
            let (l, c) = pos(n);
            places.push((l, c, true));
            set_text(n, &quoted(new));
        }
    }
    if n.name == "dsgn" {
        if let Some(head) = n.children.first_mut().filter(|h| h.name == "node") {
            if head.text().is_some_and(|t| t.eq_ignore_ascii_case(old)) {
                let (l, c) = pos(head);
                places.push((l, c, false));
                set_text(head, new);
            }
        }
    }
    for c in &mut n.children {
        rename_tree(c, old, new, places);
    }
}

fn set_text(n: &mut Node, t: &str) {
    match n.attributes.iter_mut().find(|(k, _)| k == "text") {
        Some(a) => a.1 = t.to_owned(),
        None => n.attributes.push(("text".into(), t.to_owned())),
    }
}

/// Gleiche Ersetzung im eigenen Quelltext (Token-weise; Kommentare bleiben).
fn rename_text(text: &str, old: &str, new: &str) -> String {
    let spans = source::highlight(text);
    let mut out = String::new();
    let mut last = 0;
    let mut prev_sym: Option<&str> = None;
    for s in &spans {
        let tok = &text[s.start..s.end];
        let replace = match s.kind {
            source::TokenKind::Str => source::string_value(tok)
                .is_some_and(|v| v.eq_ignore_ascii_case(old))
                .then(|| quoted(new)),
            source::TokenKind::Ident => {
                (tok.eq_ignore_ascii_case(old) && prev_sym != Some(".")).then(|| new.to_owned())
            }
            _ => None,
        };
        if let Some(r) = replace {
            out.push_str(&text[last..s.start]);
            out.push_str(&r);
            last = s.end;
        }
        if s.kind != source::TokenKind::Comment {
            prev_sym = (s.kind == source::TokenKind::Symbol).then_some(tok);
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Skript (FSXMLBIN) mit Elementnamen nach `map` (alt, neu) geändert: Zeichenketten und
/// Designator-Anfänge wie beim Umbenennen (Z6, Einfügen). `None`, wenn nichts zu ändern ist
/// oder das Skript nicht lesbar ist.
pub fn rename_names_in_data(data: &[u8], map: &[(String, String)]) -> Option<Vec<u8>> {
    let mut tree = read_fsxml(data).ok()?;
    let mut found = Vec::new();
    for (old, new) in map {
        rename_tree(&mut tree, old, new, &mut found);
    }
    if found.is_empty() {
        return None;
    }
    write_fsxml(&tree).ok()
}

/// Fundstellen von `old` in allen Skripten und die Änderungen, die sie durch `new` ersetzen
/// (Ressourcen und eigene Quelltexte).
pub fn rename_in_scripts(
    skin: &Skin,
    history: &History,
    old: &str,
    new: &str,
) -> (Vec<ScriptPlace>, Vec<Change>, Vec<TextChange>) {
    let (mut places, mut changes, mut texts) = (Vec::new(), Vec::new(), Vec::new());
    for (i, r) in skin.resources.iter().enumerate() {
        if r.kind != ResourceKind::Script {
            continue;
        }
        let key = text_key(&r.name);
        let own = history.text(&key);
        // Fundstellen im eigenen Text (falls vorhanden), sonst im Baum
        let mut found = Vec::new();
        let mut tree = read_fsxml(&r.data).ok();
        if let Some(t) = tree.as_mut() {
            rename_tree(t, old, new, &mut found);
        }
        if let Some(text) = own {
            let renamed = rename_text(text, old, new);
            if renamed != text {
                // Positionen aus dem übersetzten eigenen Text
                found.clear();
                if let Ok(mut t) = source::compile(text) {
                    rename_tree(&mut t, old, new, &mut found);
                }
                if found.is_empty() {
                    found.push((0, 0, true));
                }
                texts.push(TextChange {
                    key: key.clone(),
                    before: Some(text.to_owned()),
                    after: Some(renamed.clone()),
                });
                // Baum aus dem neuen Text, wenn übersetzbar
                if let Ok(t) = source::compile(&renamed) {
                    tree = Some(t);
                }
            }
        }
        if found.is_empty() {
            continue;
        }
        places.extend(found.iter().map(|&(line, column, literal)| ScriptPlace {
            script: r.name.clone(),
            line,
            column,
            literal,
        }));
        if let Some(data) = tree.and_then(|t| write_fsxml(&t).ok()) {
            if data != r.data {
                changes.push(Change {
                    index: i,
                    before: Some(r.clone()),
                    after: Some(Resource { data, ..r.clone() }),
                });
            }
        }
    }
    (places, changes, texts)
}

#[cfg(test)]
mod tests;
