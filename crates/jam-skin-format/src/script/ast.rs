//! Typisierter Syntaxbaum (Spec §2): Programm, Routinen, Anweisungen, Designatoren.

use super::expr::{expr_from_node, Expr};
use super::{Node, Pos};
use crate::error::{Error, Result};

fn err(node: &Node, msg: impl Into<String>) -> Error {
    let ctx = match node.pos() {
        Some(p) => format!("Skript, Knoten „{}“ bei {p}", node.name),
        None => format!("Skript, Knoten „{}“", node.name),
    };
    Error::invalid(ctx, msg)
}

fn expect_name(node: &Node, name: &str) -> Result<()> {
    if node.name == name {
        Ok(())
    } else {
        Err(err(node, format!("„{name}“ erwartet")))
    }
}

fn child<'a>(node: &'a Node, i: usize, what: &str) -> Result<&'a Node> {
    node.children
        .get(i)
        .ok_or_else(|| err(node, format!("Kind {i} ({what}) fehlt")))
}

fn expect_count(node: &Node, n: usize) -> Result<()> {
    if node.children.len() == n {
        Ok(())
    } else {
        Err(err(
            node,
            format!("{} Kinder statt {n}", node.children.len()),
        ))
    }
}

/// Bezeichner mit Position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    /// Name.
    pub name: String,
    /// Position.
    pub pos: Option<Pos>,
}

impl Ident {
    fn from_node(node: &Node) -> Result<Self> {
        let name = node
            .text()
            .ok_or_else(|| err(node, "Attribut „text“ fehlt"))?
            .to_owned();
        Ok(Ident {
            name,
            pos: node.pos(),
        })
    }
}

/// Konstante `const Name = Ausdruck`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstDecl {
    /// Name.
    pub name: Ident,
    /// Wert.
    pub value: Expr,
}

/// Variablen- bzw. Parametergruppe mit gemeinsamem Typ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarGroup {
    /// Namen.
    pub names: Vec<Ident>,
    /// Typname (Groß-/Kleinschreibung egal).
    pub type_name: String,
}

impl VarGroup {
    fn from_node(node: &Node) -> Result<Self> {
        expect_name(node, "var")?;
        let (ty, idents) = node
            .children
            .split_last()
            .ok_or_else(|| err(node, "leere Variablengruppe"))?;
        if idents.is_empty() {
            return Err(err(node, "Variablengruppe ohne Bezeichner"));
        }
        expect_name(ty, "type")?;
        let names = idents
            .iter()
            .map(|i| {
                expect_name(i, "ident")?;
                Ident::from_node(i)
            })
            .collect::<Result<_>>()?;
        Ok(VarGroup {
            names,
            type_name: Ident::from_node(ty)?.name,
        })
    }
}

/// Parametergruppe; `by_ref` = Übergabe per Referenz (`var`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamGroup {
    /// Referenzparameter.
    pub by_ref: bool,
    /// Namen und Typ.
    pub group: VarGroup,
}

/// Art der Routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoutineKind {
    /// `procedure`
    Procedure,
    /// `function` (Ergebnis über `Result`)
    Function,
}

/// Prozedur oder Funktion.
#[derive(Debug, Clone, PartialEq)]
pub struct Routine {
    /// Art.
    pub kind: RoutineKind,
    /// Name.
    pub name: Ident,
    /// Parameter.
    pub params: Vec<ParamGroup>,
    /// Ergebnistyp (nur Funktionen).
    pub result_type: Option<String>,
    /// Lokale Variablen.
    pub locals: Vec<VarGroup>,
    /// Verschachtelte Routinen.
    pub nested: Vec<Routine>,
    /// Rumpf (`begin … end`).
    pub body: Vec<Statement>,
}

impl Routine {
    fn from_node(node: &Node) -> Result<Self> {
        let kind = match node.name.as_str() {
            "procedure" => RoutineKind::Procedure,
            "function" => RoutineKind::Function,
            _ => return Err(err(node, "„procedure“ oder „function“ erwartet")),
        };
        let first = child(node, 0, "name")?;
        expect_name(first, "name")?;
        let mut r = Routine {
            kind,
            name: Ident::from_node(first)?,
            params: Vec::new(),
            result_type: None,
            locals: Vec::new(),
            nested: Vec::new(),
            body: Vec::new(),
        };
        let mut body = None;
        for c in &node.children[1..] {
            if body.is_some() {
                return Err(err(c, "Knoten nach dem Rumpf der Routine"));
            }
            match c.name.as_str() {
                "parameters" => r.params = params_from_node(c)?,
                "type" => r.result_type = Some(Ident::from_node(c)?.name),
                "var" => r.locals.push(VarGroup::from_node(c)?),
                "procedure" | "function" => r.nested.push(Routine::from_node(c)?),
                "compoundstmt" => body = Some(compound(c)?),
                other => {
                    return Err(err(
                        c,
                        format!("unbekannter Knotentyp „{other}“ in Routine"),
                    ))
                }
            }
        }
        r.body = body.ok_or_else(|| err(node, "Rumpf (compoundstmt) fehlt"))?;
        Ok(r)
    }
}

fn params_from_node(node: &Node) -> Result<Vec<ParamGroup>> {
    let mut out = Vec::new();
    let mut by_ref = false;
    for c in &node.children {
        match c.name.as_str() {
            "varparams" => by_ref = true,
            "var" => {
                out.push(ParamGroup {
                    by_ref,
                    group: VarGroup::from_node(c)?,
                });
                by_ref = false;
            }
            other => {
                return Err(err(
                    c,
                    format!("unbekannter Knotentyp „{other}“ in Parametern"),
                ))
            }
        }
    }
    if by_ref {
        return Err(err(node, "„varparams“ ohne folgende Gruppe"));
    }
    Ok(out)
}

/// Glied eines Designators mit seinen Argumenten.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignatorPart {
    /// Bezeichner (Variable, Eigenschaft, Methode, Konstante wie `nil`/`True`).
    pub name: String,
    /// Position.
    pub pos: Option<Pos>,
    /// Argumente (unmittelbar folgende `expr`-Kinder).
    pub args: Vec<Expr>,
}

/// Bezeichnerkette mit Argumenten, z. B. `FindObject('x').Get('Position')`.
#[derive(Debug, Clone, PartialEq)]
pub struct Designator {
    /// Glieder (mindestens eines).
    pub parts: Vec<DesignatorPart>,
}

impl Designator {
    /// Aus einem `dsgn`-Knoten.
    pub fn from_node(node: &Node) -> Result<Self> {
        expect_name(node, "dsgn")?;
        let mut parts: Vec<DesignatorPart> = Vec::new();
        for c in &node.children {
            match c.name.as_str() {
                "node" => parts.push(DesignatorPart {
                    name: Ident::from_node(c)?.name,
                    pos: c.pos(),
                    args: Vec::new(),
                }),
                "expr" => {
                    let e = expr_from_node(c)?;
                    parts
                        .last_mut()
                        .ok_or_else(|| err(c, "Argument vor dem ersten Glied"))?
                        .args
                        .push(e);
                }
                other => {
                    return Err(err(
                        c,
                        format!("unbekannter Knotentyp „{other}“ im Designator"),
                    ))
                }
            }
        }
        if parts.is_empty() {
            return Err(err(node, "Designator ohne Glied"));
        }
        Ok(Designator { parts })
    }

    /// Glieder als Punkt-Kette ohne Argumente (für Ausgaben), z. B. `FindObject.Get`.
    pub fn path(&self) -> String {
        self.parts
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(".")
    }
}

/// Zweig einer `case`-Anweisung.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseBranch {
    /// Auswahlwerte.
    pub values: Vec<Expr>,
    /// Anweisung.
    pub body: Statement,
}

/// Anweisung.
#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    /// `begin … end`
    Compound(Vec<Statement>),
    /// `Ziel := Wert`
    Assign {
        /// Ziel.
        target: Designator,
        /// Wert.
        value: Expr,
    },
    /// Aufruf als Anweisung.
    Call(Designator),
    /// `if … then … else …`
    If {
        /// Bedingung.
        cond: Expr,
        /// then-Zweig.
        then_branch: Box<Statement>,
        /// else-Zweig.
        else_branch: Option<Box<Statement>>,
    },
    /// `case … of`
    Case {
        /// Ausdruck.
        selector: Expr,
        /// Zweige.
        branches: Vec<CaseBranch>,
        /// `else`-Zweig (Knoten `elsestmt` als letztes Kind, nicht beobachtet [UNBESTÄTIGT]).
        else_branch: Option<Box<Statement>>,
    },
    /// `for var := from to|downto to do body`
    For {
        /// Laufvariable.
        var: Ident,
        /// Startwert.
        from: Expr,
        /// Endwert.
        to: Expr,
        /// Rumpf.
        body: Box<Statement>,
        /// `downto` (Attribut `text="downto"` am `forstmt`, nicht beobachtet [UNBESTÄTIGT]).
        downto: bool,
    },
    /// `while cond do body` (Knoten `whilestmt` mit `expr Anweisung`, nicht beobachtet
    /// [UNBESTÄTIGT]).
    While {
        /// Bedingung.
        cond: Expr,
        /// Rumpf.
        body: Box<Statement>,
    },
    /// `repeat … until cond` (Knoten `repeatstmt` mit `Anweisung* expr`, nicht beobachtet
    /// [UNBESTÄTIGT]).
    Repeat {
        /// Rumpf.
        body: Vec<Statement>,
        /// Abbruchbedingung.
        until: Expr,
    },
    /// `with Objekt do …`
    With {
        /// Objekt.
        object: Designator,
        /// Rumpf.
        body: Box<Statement>,
    },
    /// `exit`
    Exit,
    /// `try … finally … end` (Spec v1.2): Knoten `trystmt` mit flachen Anweisungen und
    /// `finallystmt` als letztem Kind.
    TryFinally {
        /// Anweisungen des `try`-Teils.
        body: Vec<Statement>,
        /// Anweisungen des `finally`-Teils (laufen immer).
        finally: Vec<Statement>,
    },
}

fn compound(node: &Node) -> Result<Vec<Statement>> {
    expect_name(node, "compoundstmt")?;
    node.children.iter().map(Statement::from_node).collect()
}

/// Zweig `thenstmt`/`elsestmt`: genau eine Anweisung (tolerant: keine = leer).
fn branch(node: &Node, name: &str) -> Result<Statement> {
    expect_name(node, name)?;
    match node.children.as_slice() {
        [] => Ok(Statement::Compound(Vec::new())),
        [s] => Statement::from_node(s),
        _ => Err(err(node, "mehr als eine Anweisung im Zweig")),
    }
}

impl Statement {
    /// Aus einem Anweisungsknoten.
    pub fn from_node(node: &Node) -> Result<Self> {
        Ok(match node.name.as_str() {
            "compoundstmt" => Statement::Compound(compound(node)?),
            "assignstmt" => {
                expect_count(node, 2)?;
                Statement::Assign {
                    target: Designator::from_node(&node.children[0])?,
                    value: expr_from_node(&node.children[1])?,
                }
            }
            "callstmt" => {
                expect_count(node, 1)?;
                Statement::Call(Designator::from_node(&node.children[0])?)
            }
            "ifstmt" => {
                if !(2..=3).contains(&node.children.len()) {
                    return Err(err(node, "2 oder 3 Kinder erwartet"));
                }
                Statement::If {
                    cond: expr_from_node(&node.children[0])?,
                    then_branch: Box::new(branch(&node.children[1], "thenstmt")?),
                    else_branch: match node.children.get(2) {
                        Some(e) => Some(Box::new(branch(e, "elsestmt")?)),
                        None => None,
                    },
                }
            }
            "casestmt" => {
                let selector = expr_from_node(child(node, 0, "expr")?)?;
                let mut branches = Vec::new();
                let mut else_branch = None;
                let mut sels = &node.children[1..];
                if let Some((last, rest)) = sels.split_last() {
                    if last.name == "elsestmt" {
                        else_branch = Some(Box::new(branch(last, "elsestmt")?));
                        sels = rest;
                    }
                }
                for sel in sels {
                    expect_name(sel, "caseselector")?;
                    expect_count(sel, 2)?;
                    let set = &sel.children[0];
                    expect_name(set, "set")?;
                    if set.children.is_empty() {
                        return Err(err(set, "leere Werteliste"));
                    }
                    let values = set
                        .children
                        .iter()
                        .map(expr_from_node)
                        .collect::<Result<_>>()?;
                    branches.push(CaseBranch {
                        values,
                        body: Statement::from_node(&sel.children[1])?,
                    });
                }
                if branches.is_empty() {
                    return Err(err(node, "case ohne Zweige"));
                }
                Statement::Case {
                    selector,
                    branches,
                    else_branch,
                }
            }
            "forstmt" => {
                expect_count(node, 4)?;
                let v = &node.children[0];
                expect_name(v, "ident")?;
                Statement::For {
                    var: Ident::from_node(v)?,
                    from: expr_from_node(&node.children[1])?,
                    to: expr_from_node(&node.children[2])?,
                    body: Box::new(Statement::from_node(&node.children[3])?),
                    downto: node
                        .text()
                        .is_some_and(|t| t.eq_ignore_ascii_case("downto")),
                }
            }
            "whilestmt" => {
                expect_count(node, 2)?;
                Statement::While {
                    cond: expr_from_node(&node.children[0])?,
                    body: Box::new(Statement::from_node(&node.children[1])?),
                }
            }
            "repeatstmt" => {
                let (last, body) = node
                    .children
                    .split_last()
                    .ok_or_else(|| err(node, "Abbruchbedingung fehlt"))?;
                Statement::Repeat {
                    body: body
                        .iter()
                        .map(Statement::from_node)
                        .collect::<Result<_>>()?,
                    until: expr_from_node(last)?,
                }
            }
            "with" => {
                expect_count(node, 2)?;
                Statement::With {
                    object: Designator::from_node(&node.children[0])?,
                    body: Box::new(Statement::from_node(&node.children[1])?),
                }
            }
            "exit" => Statement::Exit,
            "trystmt" => {
                let (last, body) = node
                    .children
                    .split_last()
                    .ok_or_else(|| err(node, "„finallystmt“ fehlt"))?;
                if last.name != "finallystmt" {
                    return Err(err(
                        last,
                        "letztes Kind von „trystmt“ muss „finallystmt“ sein",
                    ));
                }
                Statement::TryFinally {
                    body: body
                        .iter()
                        .map(Statement::from_node)
                        .collect::<Result<_>>()?,
                    finally: last
                        .children
                        .iter()
                        .map(Statement::from_node)
                        .collect::<Result<_>>()?,
                }
            }
            other => return Err(err(node, format!("unbekannter Knotentyp „{other}“"))),
        })
    }
}

/// Ein Skript (Wurzelknoten `program`).
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Konstanten.
    pub consts: Vec<ConstDecl>,
    /// Routinen auf oberster Ebene.
    pub routines: Vec<Routine>,
    /// Hauptblock (meist leer).
    pub main: Vec<Statement>,
}

impl Program {
    /// Wandelt den generischen Knotenbaum in den typisierten Syntaxbaum.
    pub fn from_node(root: &Node) -> Result<Self> {
        expect_name(root, "program")?;
        let mut p = Program {
            consts: Vec::new(),
            routines: Vec::new(),
            main: Vec::new(),
        };
        let mut seen_main = false;
        for c in &root.children {
            match c.name.as_str() {
                "const" => {
                    expect_count(c, 2)?;
                    expect_name(&c.children[0], "ident")?;
                    p.consts.push(ConstDecl {
                        name: Ident::from_node(&c.children[0])?,
                        value: expr_from_node(&c.children[1])?,
                    });
                }
                "procedure" | "function" => p.routines.push(Routine::from_node(c)?),
                "compoundstmt" => {
                    if seen_main {
                        return Err(err(c, "zweiter Hauptblock"));
                    }
                    seen_main = true;
                    p.main = compound(c)?;
                }
                // Laut Spec immer leer; Inhalt wird ignoriert ([UNBESTÄTIGT]).
                "types" => {}
                other => return Err(err(c, format!("unbekannter Knotentyp „{other}“"))),
            }
        }
        Ok(p)
    }

    /// Routine auf oberster Ebene nach Namen (ohne Beachtung der Groß-/Kleinschreibung).
    pub fn routine(&self, name: &str) -> Option<&Routine> {
        self.routines
            .iter()
            .find(|r| r.name.name.eq_ignore_ascii_case(name))
    }

    /// Einstiegspunkt `Execute` (Spec §3).
    pub fn entry_point(&self) -> Option<&Routine> {
        self.routine("Execute")
    }
}
