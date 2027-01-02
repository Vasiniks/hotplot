//! Tables. A column whose header is a free name is typed cell by cell and is a list other formulas can use; any other header is
//! worked out: x_1^2.
use crate::graph::{names_in, Graph};
use crate::parse::{split_define, wrong, Ast, Cmp, Name};
use crate::plots::Plot;
use crate::value::{Ty, Val};
use serde_json::Value as Json;
use std::collections::HashSet;

pub struct Column {
    /// as in the state: latex, color, hidden, points, lines, dragMode ...
    pub json: Json,
    /// colorLatex, pointSize, pointOpacity, lineWidth, lineOpacity
    pub parts: Vec<(&'static str, u32)>,
    /// its values; None: no header and nothing typed
    pub def: Option<u32>,
    /// the name in its header, if the cells are typed
    pub name: Option<Name>,
    /// the definition behind each typed cell that is more than a number; None for a number and for an empty cell
    pub cells: Vec<Option<u32>>,
    /// a name with an index is there for the whole graph; x, y, r, t and \theta only for this table
    own: bool,
    /// the same header twice in this table
    again: bool,
}

/// what a table says of a column: its mistake, those of its cells, and what the cells show
#[derive(Clone, Debug, Default)]
pub struct ColumnSays {
    pub error: Option<String>,
    pub cells: Vec<Option<String>>,
    /// LaTeX; of a typed cell beside what is typed if that is no plain number, of a computed one instead
    pub shown: Vec<String>,
    /// the cells can't be typed into: the header is a formula
    pub computed: bool,
}

const PARTS: [&str; 5] = ["colorLatex", "pointSize", "pointOpacity", "lineWidth", "lineOpacity"];
const HEADER: &str = "Table headers must be simple expressions.";
const ENTRY: &str = "Table entries must be simple expressions.";

/// the name a header consists of
pub fn header_name(latex: &str) -> Option<String> {
    let l = latex.trim();
    if matches!(l, "x" | "y") {
        return Some(l.into());
    }
    if l == "\\pi" || l == "\\infty" || l.contains('=') {
        return None;
    }
    if l == "r" {
        return Some(l.into());
    }
    split_define(&format!("{l}=0")).filter(|s| s.1.is_none()).map(|s| s.0)
}
fn is_local(n: &str) -> bool {
    matches!(n, "x" | "y" | "r" | "t" | "\\theta")
}
/// the last cell with something in it ends a column
fn typed(c: &Json) -> Vec<&str> {
    let all: Vec<&str> = c["values"].as_array().map(|v| v.iter().map(|c| c.as_str().unwrap_or("")).collect()).unwrap_or_default();
    let n = all.iter().rposition(|c| !c.trim().is_empty()).map_or(0, |k| k + 1);
    all[..n].to_vec()
}
/// why this can't stand in a table at all
fn not_simple(a: &Ast) -> Option<&'static str> {
    Some(match a {
        Ast::Regress(..) => "Regressions are not allowed.",
        Ast::Compare(_, how) => if how.contains(&Cmp::Eq) { "Equations are not allowed." } else { "Inequalities are not allowed." },
        Ast::List(l) if !matches!(l[..], [Ast::Range(..)]) => "Lists are not allowed.",
        _ => return None,
    })
}

impl Graph {
    /// names that the headers of a table give a value, before anything else is read. `defined`: by the formulas of the graph
    pub fn name_columns(&mut self, e: &Json) {
        let mut own = HashSet::new();
        for c in e["columns"].as_array().into_iter().flatten() {
            let Some(name) = header_name(c["latex"].as_str().unwrap_or("")).filter(|n| !is_local(n)) else { continue };
            let n = self.names.id(&name);
            if self.defined.contains(&n) && !self.columns.contains(&n) {
                continue;
            }
            if !self.defined.insert(n) || !own.insert(n) {
                self.twice.insert(n);
            }
            self.columns.insert(n);
        }
    }

    pub fn read_table(&mut self, e: &Json, id: &str, at: usize) -> Vec<Column> {
        let list: Vec<&Json> = e["columns"].as_array().into_iter().flatten().collect();
        let mut out: Vec<Column> = vec![];
        // x, y, t ... stand for their column everywhere in the table
        let mut locals: Vec<(Name, Ast)> = vec![];
        let mut heads = vec![];
        for (k, c) in list.iter().enumerate() {
            let name = header_name(c["latex"].as_str().unwrap_or("")).map(|n| (self.names.id(&n), is_local(&n))).filter(|&(n, local)| local || self.columns.contains(&n));
            self.grow();
            let name = name.filter(|&(n, _)| k > 0 || !matches!(&self.names.list[n as usize][..], "y" | "r" | "\\theta"));
            if let Some((n, _)) = name.filter(|n| n.1 || self.twice.contains(&n.0)) {
                let d = self.names.id(&format!("table {id} column {k} "));
                self.grow();
                locals.push((n, Ast::Name(d)));
            }
            heads.push(name);
        }
        for (k, c) in list.iter().enumerate() {
            let latex = c["latex"].as_str().unwrap_or("");
            let label = self.names.id(&format!("table {id} column {k} "));
            self.grow();
            let mut column = Column { json: (*c).clone(), parts: vec![], def: None, name: None, cells: vec![], own: false, again: false };
            for p in PARTS {
                if let Some(l) = c[p].as_str().filter(|l| !l.is_empty()) {
                    let l = l.to_string();
                    self.writing = format!("id{id}::tr0::tc{k}::{}{k}", match p { "colorLatex" => "cl", "pointSize" => "ps", "pointOpacity" => "po", "lineWidth" => "lw", _ => "lo" });
                    column.parts.push((p, self.add_formula(&format!("table {id} column {k} {p}"), &l, at)));
                }
            }
            if let Some((n, local)) = heads[k] {
                let again = !local && list.iter().enumerate().any(|(j, _)| j != k && heads[j] == heads[k]);
                let mut cells = vec![];
                for (row, text) in typed(c).into_iter().enumerate() {
                    self.writing = format!("id{id}::tr{}::tc{k}", row + 1);
                    let (cell, d) = self.read_cell(text, &format!("table {id} column {k} row {row} "), n, &locals, at);
                    cells.push(cell);
                    column.cells.push(d);
                }
                // a second table with the same header has its own values
                let twice = !local && self.twice.contains(&n);
                column.again = again;
                let d = if local || twice { label } else { n };
                self.put(d, None, if again { wrong(self.twice_text(n)) } else { Ok(Ast::Cells(cells)) }, at);
                if twice && self.defs[n as usize].item == usize::MAX {
                    self.put(n, None, wrong(self.twice_text(n)), at);
                }
                (column.def, column.name, column.own) = (Some(d), Some(n), local || twice);
            } else {
                let empty = latex.trim().is_empty();
                if empty && typed(c).is_empty() && k == list.len() - 1 && k > 0 {
                    out.push(column);
                    continue;
                }
                let first = k == 0 && matches!(header_name(latex).as_deref(), Some("y" | "r" | "\\theta"));
                let generic = || format!("{HEADER} This type of expression is not allowed.");
                let ast = if first {
                    wrong("First column may not be 'y', 'r', or '\u{3b8}'.")
                } else if empty {
                    wrong(generic())
                } else if split_define(latex).is_some_and(|s| s.1.is_some()) {
                    wrong(format!("{HEADER} Function definitions are not allowed."))
                } else {
                    self.writing = format!("id{id}::tr0::tc{k}");
                    match self.read(latex) {
                        Err(e) if e.unknown => Err(e),
                        Err(_) => wrong(generic()),
                        Ok(a) => match not_simple(&a) {
                            Some(why) => wrong(format!("{HEADER} {why}")),
                            None => Ok(self.with_locals(a, &locals)),
                        },
                    }
                };
                self.grow();
                self.put(label, None, ast, at);
                column.def = Some(label);
            }
            out.push(column);
        }
        out
    }
    /// only the columns that the formula reads itself: others would make it look for them everywhere
    fn with_locals(&mut self, a: Ast, locals: &[(Name, Ast)]) -> Ast {
        if locals.is_empty() {
            return a;
        }
        Ast::With(a.into(), locals.to_vec())
    }
    fn read_cell(&mut self, text: &str, label: &str, column: Name, locals: &[(Name, Ast)], at: usize) -> (Ast, Option<u32>) {
        let text = text.trim();
        let nothing = Ast::Num(crate::num::NAN);
        if text.is_empty() {
            return (nothing, None);
        }
        let ast = if split_define(text).is_some_and(|s| s.1.is_some()) { wrong(format!("{ENTRY} Function definitions are not allowed.")) } else {
            match self.read(text) {
                Ok(a) if crate::graph::is_plain(&a) => return (if let Ast::Neg(n) = &a { if let Ast::Num(n) = **n { Ast::Num(n.neg()) } else { a } } else { a }, None),
                Err(e) if e.unknown => Err(e),
                Err(e) if e.text.starts_with("Points are") => Err(e),
                Err(_) => wrong(format!("{ENTRY} This type of expression is not allowed.")),
                Ok(a) => match not_simple(&a) {
                    Some(why) => wrong(format!("{ENTRY} {why}")),
                    None => Ok(a),
                },
            }
        };
        let n = self.names.id(label);
        self.grow();
        // its own column has no value yet in here
        let mut found = HashSet::new();
        if let Ok(a) = &ast {
            names_in(a, &mut vec![], &mut found);
        }
        let ast = ast.map(|a| {
            let others: Vec<(Name, Ast)> = locals.iter().filter(|l| l.0 != column).cloned().collect();
            let a = self.with_locals(a, &others);
            if !found.contains(&column) { return a }
            let own = self.names.id("the column itself ");
            self.grow();
            if self.defs[own as usize].ast.is_none() {
                self.put(own, None, Ok(Ast::Num(crate::num::ONE)), usize::MAX);
            }
            self.own_cells.insert(n, column);
            Ast::With(a.into(), vec![(column, Ast::Name(own))])
        });
        self.put(n, None, ast, at);
        (Ast::Name(n), Some(n))
    }

    /// what is wrong with a cell; its value counts as undefined then
    pub fn cell_error(&mut self, d: Name) -> Option<String> {
        match self.kind_of(d) {
            Err(e) => Some(e.text),
            Ok(_) if self.own_cells.contains_key(&d) => Some(self.free_text(self.own_cells[&d])),
            Ok(Ty::Num | Ty::Thing(crate::value::Thing::Matrix | crate::value::Thing::Angle | crate::value::Thing::Complex)) => None,
            Ok(t) => Some(format!("Table entry cannot be {}.", t.text())),
        }
    }

    /// what is wrong with a header
    pub fn column_error(&mut self, i: usize, k: usize) -> Option<String> {
        let d = self.items[i].columns[k].def?;
        match self.kind_of(d) {
            Ok(Ty::Num | Ty::Nums | Ty::Empty) => None,
            Ok(Ty::Thing(crate::value::Thing::Complex | crate::value::Thing::Angle) | Ty::Things(crate::value::Thing::Complex | crate::value::Thing::Angle)) => None,
            Ok(t) => Some(format!("Table header cannot be {}.", t.text())),
            Err(e) => {
                // several names without a value: all of them are told
                let latex = self.items[i].columns[k].json["latex"].as_str().unwrap_or("").to_string();
                if e.text.starts_with("Too many variables") {
                    if let Ok(a) = self.read(&latex) {
                        self.grow();
                        let own: Vec<Name> = self.items[i].columns.iter().filter(|c| c.own).filter_map(|c| c.name).collect();
                        let free = self.free_names(&a, &own);
                        if let Ok(t) = self.kind_with(&format!("table header {k}"), &a, &[], &free) {
                            if t == Ty::Empty {
                                return None;
                            }
                            if !matches!(t, Ty::Num | Ty::Nums) {
                                return Some(format!("Table header cannot be {}.", t.text()));
                            }
                        }
                        if !free.is_empty() {
                            let free: Vec<String> = free.into_iter().map(|n| self.shown_name(n)).collect();
                            return Some(format!("Too many variables. Try defining {}.", crate::check::listed(&free, "or")));
                        }
                    }
                }
                Some(e.text)
            }
        }
    }

    /// The values of a column; a single number as often as the table has rows. None if it is in error.
    pub fn column(&mut self, i: usize, k: usize) -> Option<Val> {
        if self.column_error(i, k).is_some() {
            return None;
        }
        let d = self.items[i].columns[k].def?;
        if self.kind_of(d).is_err() {
            return Some(Val::undefined(Ty::Empty));
        }
        self.fresh(d);
        let v = self.defs[d as usize].val.clone();
        if !matches!(v, Val::Num(_) | Val::Thing(_)) {
            return Some(v);
        }
        let mut rows = 1;
        for j in 0..self.items[i].columns.len() {
            let Some(o) = self.items[i].columns[j].def.filter(|_| self.column_error(i, j).is_none()) else { continue };
            if self.defs[o as usize].ty.is_list() {
                self.fresh(o);
                rows = rows.max(self.defs[o as usize].val.len());
            }
        }
        let ty = self.defs[d as usize].ty;
        Some(Val::collect(ty, (0..rows).map(|_| v.clone())))
    }

    pub fn table_says(&mut self, i: usize) -> Vec<ColumnSays> {
        (0..self.items[i].columns.len()).map(|k| {
            let c = &self.items[i].columns[k];
            let computed = c.again || c.name.is_none() && c.json["latex"].as_str().is_some_and(|l| !l.trim().is_empty());
            let mut cells = c.cells.clone();
            let error = self.column_error(i, k);
            if error.is_some() {
                cells.clear();
            }
            let cells: Vec<Option<String>> = cells.into_iter().map(|d| d.and_then(|d| self.cell_error(d))).collect();
            let values = self.column(i, k);
            let shown = values.map_or(vec![], |v| (0..v.len()).map(|r| if cells.get(r).is_some_and(|c| c.is_some()) { String::new() } else { crate::print::cell(&v.at(r)) }).collect());
            ColumnSays { error, cells, shown, computed }
        }).collect()
    }

    /// the points and lines of a table: one entry for each column that is drawn, none for one in error.
    pub fn table_plots(&mut self, i: usize) -> Vec<Plot> {
        let n = self.items[i].columns.len();
        if self.items[i].hidden || n < 2 {
            return vec![];
        }
        let numbers = |v: Option<Val>| v.map(|v| crate::complex::plainly(v, false));
        let Some(Val::Nums(x)) = numbers(self.column(i, 0)) else { return vec![] };
        let mut out = vec![];
        for k in 1..n {
            if self.items[i].columns[k].json["hidden"] == true {
                continue;
            }
            let Some(Val::Nums(y)) = numbers(self.column(i, k)) else { continue };
            let points = x.iter().zip(y.iter()).map(|(x, y)| if x.v().is_finite() && y.v().is_finite() { [x.v(), y.v()] } else { [f64::NAN; 2] }).collect();
            out.push(Plot::Column { column: k, points });
        }
        out
    }

    /// Type into a cell. A row further down makes the column longer.
    pub fn write_cell(&mut self, i: usize, k: usize, row: usize, latex: &str) {
        let Some(n) = self.items[i].columns[k].name else { return };
        let d = self.items[i].columns[k].def.unwrap();
        // what an action wrote is in the cells first
        self.items[i].columns[k].json = self.column_json(i, k);
        let mut values: Vec<Json> = self.items[i].columns[k].json["values"].as_array().cloned().unwrap_or_default();
        while values.len() <= row {
            values.push("".into());
        }
        values[row] = latex.into();
        self.items[i].columns[k].json["values"] = values.into();
        let json = self.items[i].columns[k].json.clone();
        let id = self.items[i].id.clone();
        let before = self.kind_of(d).ok();
        let locals: Vec<(Name, Ast)> = self.items[i].columns.iter().filter(|c| c.own).map(|c| (c.name.unwrap(), Ast::Name(c.def.unwrap()))).collect();
        let (mut cells, mut defs) = (vec![], vec![]);
        for (row, text) in typed(&json).into_iter().enumerate() {
            let label = format!("table {id} column {k} row {row} ");
            if let Some(old) = self.names.find(&label) {
                self.own_cells.remove(&old);
                self.renew(old);
            }
            let (cell, c) = self.read_cell(text, &label, n, &locals, i);
            if let Some(c) = c {
                if let Some(a) = self.defs[c as usize].ast.clone() {
                    self.link(c, &a);
                }
            }
            cells.push(cell);
            defs.push(c);
        }
        self.items[i].columns[k].cells = defs;
        let ast = Ast::Cells(cells);
        self.link(d, &ast);
        self.now += 1;
        self.renew(d);
        self.put(d, None, Ok(ast), i);
        // another kind of list than before? Its readers are compiled again
        let below: Vec<Name> = self.all_below(d).iter().copied().collect();
        for b in below {
            if !self.defs[b as usize].fixed && self.defs[b as usize].ast.is_some() {
                self.renew(b);
            }
        }
        if self.kind_of(d).ok() != before {
            self.kinds_changed += 1;
        }
    }
    /// a dragged point of a table: only its number changes
    pub fn move_cell(&mut self, i: usize, k: usize, row: usize, to: f64) {
        self.write_cell(i, k, row, &crate::print::latex(&Val::Num(crate::num::float(to))));
    }
    /// a column as the state writes it: the list an action gave its name becomes its cells
    pub fn column_json(&self, i: usize, k: usize) -> Json {
        let c = &self.items[i].columns[k];
        let mut json = c.json.clone();
        if let Some(d) = c.def.filter(|&d| self.defs[d as usize].fixed) {
            let cells: Vec<Json> = self.defs[d as usize].val.nums().iter().map(|n| crate::print::latex(&Val::Num(*n)).into()).collect();
            json["values"] = cells.into();
        }
        json
    }
    /// may an action give this name such a value?
    pub fn column_takes(&self, n: Name, ty: Ty) -> Result<(), String> {
        if self.columns.contains(&n) && !matches!(ty, Ty::Nums | Ty::Empty | Ty::Things(crate::value::Thing::Complex)) {
            return Err(format!("Cannot update a table column to {}.", ty.text()));
        }
        Ok(())
    }
}
