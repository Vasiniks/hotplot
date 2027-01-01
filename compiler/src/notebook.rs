//! A notebook of desmos.com/notebook: a page with text, expressions and graphs.
//!
//! ```text
//! notebook.json   the page: "doc" (its rows, columns and texts) and "cells" (for each graph the folder its program is in)
//! main.plot ...   the expressions of the page: one project, as for a graph
//! graph-1/ ...    a graph of the page: a project of its own. `include "../main.plot"` gives it the names of the page
//! ```
//! What Desmos calls things: "cells" {id: {"id", "type": "expression-cell", "latex", "color" ...} or {"id", "type": "graph-cell",
//! "calculatorState"}}, and in "doc" a row > column > {"type": "expression-cell" or "graph-cell", "attrs": {"id"}}. A graph may define a
//! name of the page once more: then its own holds there.
use crate::build::{Compiled, Refused, compile, compile_with, once};
use crate::declaration::Kind;
use crate::differ;
use crate::formula::split_define;
use crate::graphs::{items, text_of, whole};
use crate::importer::{Imported, take_over};
use crate::json::{self, Object, dump, dump_indented};
use crate::project::{Files, NOTEBOOK, Project, Settings, Texts};
use crate::tidy::types_into;
use crate::tree::{Names, Str};
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub const FILE: &str = "notebook.json";
const PAGE: &str = "include \"../main.plot\"\n";
const MAIN: &str = "main.plot";

type Result<T> = std::result::Result<T, Refused>;

pub fn is_notebook(files: &dyn Files) -> bool {
    files.text(FILE).is_some()
}

pub fn is_page(state: &Object) -> bool {
    ["cells", "doc"].iter().all(|k| state.get(*k).is_some_and(Value::is_object))
}

/// a graph's files inside of those of its notebook
pub struct Part<'a> {
    pub files: &'a dyn Files,
    /// its folder; "": the page itself
    pub name: &'a str,
}

impl Part<'_> {
    fn path(&self, name: &str) -> String {
        match name.strip_prefix("../") {
            _ if self.name.is_empty() => name.into(),
            Some(outside) => outside.into(),
            None => format!("{}/{name}", self.name),
        }
    }
}

impl Files for Part<'_> {
    fn text(&self, name: &str) -> Option<String> {
        self.files.text(&self.path(name))
    }

    fn picture(&self, name: &str) -> Option<String> {
        self.files.picture(&self.path(name))
    }

    fn place(&self, name: &str) -> String {
        self.files.place(&self.path(name))
    }
}

/// files as they will be, before those that are there
struct Over<'a> {
    files: &'a dyn Files,
    new: &'a Texts,
}

impl Files for Over<'_> {
    fn text(&self, name: &str) -> Option<String> {
        self.new.text(name).or_else(|| self.files.text(name))
    }

    fn picture(&self, name: &str) -> Option<String> {
        self.new.picture(name).or_else(|| self.files.picture(name))
    }

    fn place(&self, name: &str) -> String {
        self.files.place(name)
    }
}

fn is_cell(node: &Value) -> bool {
    matches!(node["type"].as_str(), Some("expression-cell" | "graph-cell"))
}

/// the ids of the cells, as they stand on the page
fn in_doc(node: &Value, out: &mut Vec<String>) {
    if is_cell(node) {
        out.extend(node["attrs"]["id"].as_str().map(String::from));
    } else {
        node["content"].as_array().into_iter().flatten().for_each(|x| in_doc(x, out));
    }
}

fn cells(page: &Object) -> &Object {
    page["cells"].as_object().expect("is_page")
}

fn by_place(page: &Object) -> Vec<&String> {
    let mut ids = vec![];
    in_doc(&page["doc"], &mut ids);
    let mut out: Vec<&String> = cells(page).keys().collect();
    out.sort_by_key(|i| ids.iter().position(|id| id == *i).unwrap_or(ids.len()));
    out
}

fn read(files: &dyn Files) -> Result<Object> {
    let place = files.place(FILE);
    let page = json::parse(&files.text(FILE).unwrap_or_default()).map_err(|e| Refused(format!("{place}: {e}")))?;
    match page {
        Value::Object(page) if is_page(&page) => Ok(page),
        _ => Err(Refused(format!("{place}: a notebook has a \"doc\" and \"cells\""))),
    }
}

/// [(id, name of its folder)] of the graphs, as they stand on the page
fn graphs(files: &dyn Files) -> Result<Vec<(String, String)>> {
    let page = read(files)?;
    let mut out: Vec<(String, String)> = vec![];
    for i in by_place(&page) {
        let Some(name) = cells(&page)[i].get("graph").filter(|name| !name.is_null()) else { continue };
        let wrong = |what: String| Err(Refused(format!("{}: cell {i}: {what}", files.place(FILE))));
        let Some(name) = name.as_str() else { return wrong("\"graph\" is the name of a folder".into()) };
        let is_plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !is_plain || files.text(&format!("{name}/{MAIN}")).is_none() {
            return wrong(format!("no program in a folder {name}"));
        }
        if out.iter().any(|(_, other)| other == name) {
            return wrong(format!("another cell has the folder {name}, too"));
        }
        out.push((i.clone(), name.into()));
    }
    Ok(out)
}

/// the folders of a notebook that are projects, "" being the page; of a project: itself
pub fn folders(files: &dyn Files) -> Result<Vec<String>> {
    let graphs = if is_notebook(files) { graphs(files)? } else { vec![] };
    Ok([String::new()].into_iter().chain(graphs.into_iter().map(|(_, name)| name)).collect())
}

/// a message about a graph names its folder, too
pub fn placed(name: &str, said: &str) -> String {
    let row = |row: &str| {
        let file = row.split_whitespace().next().filter(|first| row.starts_with(*first) && first.len() < row.len()).and_then(|first| first.strip_suffix(':')?.rsplit_once(':'));
        let is_place = file.is_some_and(|(file, line)| (file.ends_with(".plot") || file.ends_with(".settings")) && line.parse::<usize>().is_ok());
        match row.strip_prefix("../") {
            _ if !is_place || name.is_empty() => row.to_string(),
            Some(row) => row.into(),
            None => format!("{name}/{row}"),
        }
    };
    said.split('\n').map(row).collect::<Vec<_>>().join("\n")
}

/// A notebook that is compiled
pub struct Notebook {
    /// as Desmos keeps it
    pub page: Object,
    /// the page ("") and its graphs
    pub parts: Vec<(String, Compiled)>,
    /// project.json of the page
    pub set: Settings,
}

impl Notebook {
    pub fn notes(&self) -> Vec<String> {
        once(self.parts.iter().flat_map(|(name, done)| done.slow.iter().chain(&done.notes).map(move |m| placed(name, m))))
    }

    /// names without a type
    pub fn missing_types(&self) -> Vec<String> {
        self.parts.iter().flat_map(|(name, done)| done.missing_types().into_iter().filter(|m| !m.starts_with("../")).map(move |m| placed(name, &m))).collect()
    }

    pub fn told(&self) -> String {
        let many = self.parts.len() - 1;
        let rows = cells(&self.page).values().filter(|c| c["type"] == "expression-cell").count();
        format!("{many} graph{} and {rows} expressions on the page: no mistakes", if many == 1 { "" } else { "s" })
    }
}

pub fn compiled(files: &dyn Files) -> Result<Notebook> {
    let page = read(files)?;
    let mut parts: Vec<(String, Compiled)> = vec![];
    let mut states: HashMap<String, Object> = HashMap::new();
    let mut names: IndexMap<Str, Str> = IndexMap::new();
    let set = Project::new(files)?.set;
    for name in folders(files)? {
        let part = Part { files, name: &name };
        let mut project = Project::new(&part)?;
        let mut memory = project.memory()?;
        if !name.is_empty() {
            project.set.source_names = set.source_names;
            for (n, g) in &names {
                memory.names.entry(n.clone()).or_insert_with(|| g.clone());
            }
        }
        let made = compile_with(&project, memory).and_then(|mut done| Ok((done.graph(&project, false)?, done)));
        let (state, done) = made.map_err(|Refused(said)| Refused(placed(&name, &said)))?;
        let of_page = done.decls.iter().position(|d| d.is(Kind::Folder) && &**d.name() == NOTEBOOK);
        for d in done.decls.iter().filter(|d| !name.is_empty() && of_page.is_some() && d.home == of_page) {
            let (here, there) = (&done.b.names[d.name()], &names[d.name()]);
            if here != there {
                return Err(Refused(format!("{name}/memory.json: Desmos's name of {} is {here}, and {there} on the page", d.name())));
            }
        }
        if name.is_empty() {
            names = done.b.names.clone();
            let strange = items(&state).iter().filter_map(|e| e["type"].as_str()).find(|t| *t != "expression");
            if let Some(strange) = strange.or(state.get("expressions").and_then(|e| e.get("ticker")).map(|_| "ticker")) {
                return Err(Refused(format!("{MAIN}: the page of a notebook holds expressions, and no {strange}: that belongs into one of its graphs")));
            }
        }
        states.insert(name.clone(), state);
        parts.push((name, done));
    }
    let mut all = Object::new();
    for (i, c) in cells(&page) {
        let fields = c.as_object().into_iter().flatten().map(|(k, v)| match v.as_str().and_then(|name| states.get(name)) {
            Some(state) if k == "graph" => ("calculatorState".to_string(), Value::Object(state.clone())),
            _ => (k.clone(), v.clone()),
        });
        all.insert(i.clone(), Value::Object(fields.collect()));
    }
    let rows: Vec<&Object> = items(&states[""]).iter().filter_map(Value::as_object).collect();
    let mut top = all.keys().map(|i| &**i).chain(rows.iter().map(|e| text_of(e, "id"))).filter_map(number).max();
    let mut new = vec![];
    for e in rows {
        let mut i = text_of(e, "id").to_string();
        if all.contains_key(&i) {
            // a new line of the program can have the number of a graph
            top = Some(top.map_or(0, |top| top + 1));
            i = top.unwrap_or(0).to_string();
        }
        let mut e = e.clone();
        e.insert("id".into(), i.clone().into());
        e.insert("type".into(), "expression-cell".into());
        new.push((i, e));
    }
    let fresh: Vec<String> = new.iter().map(|(i, _)| i.clone()).collect();
    all.extend(new.into_iter().map(|(i, e)| (i, Value::Object(e))));
    let mut doc = without(&page["doc"], &all);
    let mut there = vec![];
    in_doc(&doc, &mut there);
    let fresh: Vec<Value> = fresh.into_iter().filter(|i| !there.contains(i))
        .map(|i| json!({"type": "row", "content": [{"type": "column", "content": [{"type": "expression-cell", "attrs": {"id": i}}]}]})).collect();
    if let (false, Some(doc)) = (fresh.is_empty(), doc.as_object_mut()) {
        doc.entry("content").or_insert_with(|| json!([])).as_array_mut().into_iter().for_each(|content| content.extend(fresh.iter().cloned()));
    }
    // as JavaScript keeps them
    let mut order: Vec<&String> = all.keys().collect();
    order.sort_by_key(|i| number(i).unwrap_or(u64::MAX));
    let all: Object = order.into_iter().map(|i| (i.clone(), all[i].clone())).collect();
    let page = page.into_iter().map(|(k, v)| match &*k {
        "cells" => (k, Value::Object(all.clone())),
        "doc" => (k, doc.clone()),
        _ => (k, v),
    }).collect();
    Ok(Notebook { page, parts, set })
}

fn number(i: &str) -> Option<u64> {
    let is_plain = i == "0" || !i.starts_with('0') && (1..=9).contains(&i.len()) && i.bytes().all(|b| b.is_ascii_digit());
    i.parse().ok().filter(|_| is_plain)
}

/// a part of the page without the cells that are gone, and without the columns and rows that held nothing else
fn without(node: &Value, cells: &Object) -> Value {
    let Some(content) = node["content"].as_array() else { return node.clone() };
    let has = |x: &Value| x["content"].as_array().is_some_and(|inside| !inside.is_empty());
    let stays = |x: &&Value| !is_cell(x) || x["attrs"]["id"].as_str().is_some_and(|i| cells.contains_key(i));
    let kept: Vec<Value> = content.iter().filter(stays).map(|x| (x, without(x, cells))).filter(|(x, new)| has(new) || !has(x)).map(|(_, new)| new).collect();
    let mut out = node.clone();
    out["content"] = kept.into();
    out
}

/// one cell per line, so that a diff shows what changed
pub fn save(page: &Object) -> String {
    let said = |s: &str| dump(&s.into());
    let rows: Vec<String> = page.iter().map(|(k, v)| match v {
        Value::Object(cells) if k == "cells" && !cells.is_empty() => {
            let rows: Vec<String> = cells.iter().map(|(i, c)| format!("    {}: {}", said(i), dump(c))).collect();
            format!("  \"cells\": {{\n{}\n  }}", rows.join(",\n"))
        }
        v => format!("  {}: {}", said(k), dump(v)),
    }).collect();
    format!("{{\n{}\n}}\n", rows.join(",\n"))
}

/// {table: the names of its rows} in the programs that are in a folder now
pub type Rows<'a> = &'a dyn Fn(&str) -> HashMap<Str, Vec<Str>>;

/// a notebook as a program. files: what is there already
pub fn take_page(files: &dyn Files, page: &Object, draft: bool, rows_in: Rows) -> Result<Imported> {
    let (all, order) = (cells(page), by_place(page));
    let mut names: IndexMap<String, String> = if is_notebook(files) { graphs(files)?.into_iter().collect() } else { IndexMap::new() };
    let mut kept = Object::new();
    for i in &order {
        let c = &all[*i];
        if c["type"] == "graph-cell" && c["calculatorState"].is_object() {
            if !names.contains_key(*i) {
                let name = (1..).map(|k| format!("graph-{k}")).find(|n| !names.values().any(|other| other == n)).unwrap_or_default();
                names.insert((*i).clone(), name);
            }
            let fields = c.as_object().into_iter().flatten().map(|(k, v)| if k == "calculatorState" { ("graph".to_string(), names[*i].clone().into()) } else { (k.clone(), v.clone()) });
            kept.insert((*i).clone(), Value::Object(fields.collect()));
        } else if c["type"] != "expression-cell" {
            kept.insert((*i).clone(), c.clone());
        }
    }
    let expressions: Vec<Object> = order.iter().filter(|i| all[**i]["type"] == "expression-cell").filter_map(|i| all[*i].as_object().cloned()).map(|mut e| {
        e.insert("type".into(), "expression".into());
        e
    }).collect();
    let mut out = Imported { said: vec!["the page".into()], ..Default::default() };
    let first = files.text("project.json").is_none();
    let state = json!({"version": 11, "graph": {}, "expressions": {"list": expressions}});
    let mut made = project_of(files, whole(state.as_object().cloned().unwrap_or_default()), draft, &rows_in(""))?;
    out.said.append(&mut made.said);
    if made.wrong == 1 {
        out.wrong = 1;
        return Ok(out);
    }
    out.wrong |= made.wrong;
    if let (true, Some(set)) = (first, made.files.get_mut("project.json")) {
        *set = set.replace("\"graph.txt\"", "\"notebook.txt\"");
    }
    out.files = made.files;
    let own = page.iter().map(|(k, v)| (k.clone(), if k == "cells" { Value::Object(kept.clone()) } else { v.clone() })).collect();
    out.files.insert(FILE.into(), dump_indented(&Value::Object(own), 2) + "\n");
    for i in kept.iter().filter(|(_, c)| c.get("graph").is_some()).map(|(i, _)| i) {
        let (Some(state), name) = (all[i]["calculatorState"].as_object(), &names[i]) else { continue };
        out.said.push(name.clone());
        let mut made = graph_of(files, &out.files, name, whole(state.clone()), &expressions, draft, &rows_in(name))?;
        out.said.append(&mut made.said);
        if made.wrong == 1 {
            (out.files, out.wrong) = (Texts::new(), 1);
            return Ok(out);
        }
        out.wrong |= made.wrong;
        out.files.extend(made.files.into_iter().map(|(file, text)| (format!("{name}/{file}"), text)));
    }
    let different = differences(&compiled(&Over { files, new: &out.files })?.page, page);
    out.said.push(format!("the whole notebook built again: {}", if different.is_empty() { "the same".to_string() } else { format!("{} DIFFERENCES", different.len()) }));
    if !different.is_empty() {
        out.said.extend(different.into_iter().take(20));
        out.wrong = 2;
    }
    Ok(out)
}

fn project_of(files: &dyn Files, state: Object, draft: bool, rows: &HashMap<Str, Vec<Str>>) -> Result<Imported> {
    let mut made = take_over(&mut Project::new(files)?, state, draft, rows)?;
    if made.wrong == 0 && let Ok(typed) = types_into(&made.files, "") {
        // it works without them, too
        made.files.extend(typed.into_iter().map(|(file, text, _)| (file.to_string(), text)));
    }
    Ok(made)
}

/// a graph of a page. It is taken over with the page's names before it, and those become an include
fn graph_of(files: &dyn Files, new: &Texts, name: &str, state: Object, rows: &[Object], draft: bool, old_rows: &HashMap<Str, Vec<Str>>) -> Result<Imported> {
    let part = Part { files, name };
    let own: Names = items(&state).iter().filter_map(|e| split_define(e["latex"].as_str().unwrap_or("")).name).collect();
    let named = |e: &&Object| split_define(text_of(e, "latex")).name.is_some_and(|n| !own.contains(&n));
    let names: Vec<Value> = rows.iter().filter(named).map(|e| {
        let mut e = e.clone();
        e.insert("id".into(), format!("notebook-{}", text_of(&e, "id")).into());
        e.insert("folderId".into(), NOTEBOOK.into());
        e.into()
    }).collect();
    if names.is_empty() {
        return project_of(&part, state, draft, old_rows);
    }
    let mut around = vec![json!({"type": "folder", "id": NOTEBOOK, "title": NOTEBOOK})];
    around.extend(names);
    around.extend(items(&state).iter().cloned());
    let mut both = state.clone();
    both.entry("expressions").or_insert_with(|| json!({}))["list"] = around.into();
    let mut made = project_of(&part, whole(both), draft, old_rows)?;
    if made.wrong != 0 {
        return Ok(made);
    }
    let mut files_then = made.files.clone();
    with_include(&mut files_then);
    let mut all = new.clone();
    all.extend(files_then.iter().map(|(file, text)| (format!("{name}/{file}"), text.clone())));
    let again = (|| {
        let part = Part { files: &all, name };
        let project = Project::new(&part)?;
        compile(&project)?.graph(&project, true)
    })();
    if again.is_ok_and(|again| differ::differences(&again, &state).is_empty()) {
        made.files = files_then;
    } else {
        // the page calls something else here
        made.said.push("note: this graph keeps a copy of the page's names".into());
    }
    Ok(made)
}

/// the folder with the page's names becomes an include
fn with_include(files: &mut Texts) {
    let title = format!("folder \"{NOTEBOOK}\"");
    let mut names: Vec<String> = files.keys().filter(|name| name.ends_with(".plot")).cloned().collect();
    names.sort();
    for name in names {
        let lines: Vec<&str> = files[&name].split('\n').collect();
        let Some(at) = lines.iter().position(|row| *row == title) else { continue };
        let end = at + 1 + lines[at + 1..].iter().take_while(|row| row.is_empty() || row.starts_with(' ')).count();
        let rest = [&lines[..at], &lines[end..]].concat().join("\n");
        let own = format!("include \"{name}\"\n");
        if name == MAIN {
            let gap = if rest.starts_with("include ") || rest.is_empty() { "" } else { "\n" };
            files.insert(name, format!("{PAGE}{gap}{rest}"));
            return;
        }
        if rest.trim().is_empty() && files[MAIN].contains(&own) {
            // it has a file of its own
            let main = files[MAIN].replacen(&own, PAGE, 1);
            files.insert(MAIN.into(), main);
            files.shift_remove(&name);
            return;
        }
    }
}

/// a cell as `whole` spells a graph
fn settled(cell: &Object) -> Object {
    let mut out = cell.clone();
    if let Some(Value::Object(state)) = out.get_mut("calculatorState") {
        *state = whole(std::mem::take(state));
    } else if text_of(cell, "type") == "expression-cell" {
        out.insert("type".into(), "expression".into());
        let state = json!({"expressions": {"list": [out]}});
        out = items(&whole(state.as_object().cloned().unwrap_or_default()))[0].as_object().cloned().unwrap_or_default();
        out.insert("type".into(), "expression-cell".into());
    }
    out
}

/// what differs between two notebooks
pub fn differences(a: &Object, b: &Object) -> Vec<String> {
    let mut out = differ::fields(a, b, "", 200, "cells");
    let ids: IndexMap<&String, ()> = cells(a).keys().chain(cells(b).keys()).map(|i| (i, ())).collect();
    let has_graph = |c: &Object| c.get("calculatorState").and_then(Value::as_object).is_some_and(|state| state.contains_key("expressions"));
    for i in ids.into_keys() {
        let [x, y] = [a, b].map(|page| cells(page).get(i).and_then(Value::as_object).map(settled));
        let (x, y) = match (x, y) {
            (Some(x), Some(y)) => (x, y),
            (x, _) => {
                out.push(format!("cell {i}: only in the {}", if x.is_none() { "second" } else { "first" }));
                continue;
            }
        };
        let both = has_graph(&x) && has_graph(&y);
        out.extend(differ::fields(&x, &y, &format!("cell {i} "), 120, if both { "calculatorState" } else { "" }));
        if both && let [Some(x), Some(y)] = [&x, &y].map(|c| c.get("calculatorState").and_then(Value::as_object)) {
            out.extend(differ::differences(x, y).into_iter().map(|m| format!("cell {i}: {m}")));
        }
    }
    out
}

/// what of a notebook or project an import writes: every .plot file and what is in "pictures", and these
pub fn known_files() -> HashSet<&'static str> {
    HashSet::from(["project.json", "names.txt", "memory.json", "graph.json", "graph.settings", FILE])
}
