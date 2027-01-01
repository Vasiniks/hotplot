//! What an editor asks the compiler: call({"do": ..., ...}) -> an answer, both JSON (the Chrome extension).
//!
//! ```text
//! compile       files, main           {"graph", "count", "places", "ids", "types", "parts", "hidden", "notes", "warnings"} or {"mistakes"}
//!                                     places: {file: {line: [first, last] item number}}, ids: {item id: [file, line, made together with others]}
//! back          files, main, before, after    back.rs: changes made in the graph, as changes of the program
//! import        graph                 {"files", "said"}, a program that makes this graph (or notebook)
//! tidy          text, types (true, false or null: leave them)     {"text"} or {"error", "line"}
//! from_desmos   text                  {"text", "left"}
//! explain       files, main, name     {"text"}
//! words         {}                    everything the language knows by itself, for colours, completing and explaining
//! ```
//! A notebook (notebook.rs; one of its files is notebook.json) compiles to {"notebook", "count", "notes"} or {"mistakes"}.
//! files is {name: text}; the text of a picture is its data address. A mistake is {"file", "line", "text"}; file and line
//! may be null.
use crate::back::write_back;
use crate::build::{Compiled, Refused, compile, roomy};
use crate::check::all_options;
use crate::declaration::{Decl, Kind};
use crate::formula::{self, split_define};
use crate::fragile::FRAGILE;
use crate::functions::about;
use crate::graphs::{items, text_of, whole};
use crate::importer::{Imported, take_over};
use crate::json::{self, Object};
use crate::notebook;
use crate::project::{Project, Texts};
use crate::python::{split_lines, strip};
use crate::settings;
use crate::signs::{GREEK, SIGNS, letters};
use crate::syntax::{BUILTINS, COLORS, Mistake, OWN, SYNTAX, TYPES, WORDS, YIELDS, write_one};
use crate::tidy::{retold, tidy, types_into};
use crate::tree::{Names, Node, Str, Tree, is_action, rename};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// the name of the program inside a project
const MAIN: &str = "main.plot";

pub enum Wrong {
    Refused(Refused),
    Mistake(Mistake),
}

impl From<Refused> for Wrong {
    fn from(r: Refused) -> Self {
        Wrong::Refused(r)
    }
}

impl From<Mistake> for Wrong {
    fn from(m: Mistake) -> Self {
        Wrong::Mistake(m)
    }
}

type Answer = Result<Value, Wrong>;

/// request and answer are JSON
pub fn call(request: &str) -> String {
    let answer = match json::parse(request) {
        Ok(q) => answer(&q),
        Err(e) => json!({"error": format!("this is no request: {e}")}),
    };
    json::dump(&answer)
}

pub fn answer(q: &Value) -> Value {
    let text = |key: &str| q[key].as_str().unwrap_or("");
    let main = q["main"].as_str().unwrap_or(MAIN);
    let done = match text("do") {
        "compile" => files_of(q, main).and_then(|files| compiled(&files, main)),
        "back" => files_as_given(q).and_then(|files| {
            let graph = |key: &str| whole(q[key].as_object().cloned().unwrap_or_default());
            Ok(write_back(files, main, graph("before"), graph("after"))?)
        }),
        "import" if q["graph"].as_object().is_some_and(notebook::is_page) => page_imported(&q["graph"]),
        "import" => imported(q["graph"].as_object().cloned().unwrap_or_default()),
        "tidy" => tidied(text("text"), q["types"].as_bool()),
        "from_desmos" => from_desmos(text("text")),
        "explain" => files_of(q, main).and_then(|files| {
            let project = Project::new(&files)?;
            Ok(json!({"text": compile(&project)?.explain(&project, text("name"))?}))
        }),
        "words" => Ok(words()),
        other => Err(Refused(format!("unknown request: {other}")).into()),
    };
    done.unwrap_or_else(|wrong| match wrong {
        Wrong::Refused(Refused(message)) => json!({"error": message}),
        Wrong::Mistake(m) if m.line == 0 => json!({"error": m.message}),
        Wrong::Mistake(m) => json!({"error": m.message, "line": m.line}),
    })
}

/// the files of a request; its main file is called main.plot in a project
fn files_of(q: &Value, main: &str) -> Result<Texts, Wrong> {
    Ok(files_as_given(q)?.into_iter().map(|(name, text)| (if name == main { MAIN.into() } else { name }, text)).collect())
}

fn files_as_given(q: &Value) -> Result<Texts, Wrong> {
    let mut out = Texts::new();
    for (name, text) in q["files"].as_object().into_iter().flatten() {
        if name.contains(':') || name.starts_with(['/', '\\']) || name.split(['/', '\\']).any(|part| part == "..") {
            return Err(Refused(format!("{name} is outside of the project")).into());
        }
        out.insert(name.clone(), text.as_str().unwrap_or("").into());
    }
    Ok(out)
}

/// what the compiler said, line by line, each with its place
pub fn mistakes(said: &str, main: &str) -> Vec<Value> {
    let (mut out, mut seen) = (vec![], HashSet::new());
    for row in said.split('\n').filter(|row| seen.insert(*row)) {
        let is_count = row.strip_suffix('s').unwrap_or(row).strip_suffix(" mistake").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if row.is_empty() || is_count {
            continue;
        }
        let own = |end: &'static str| row.split_once(&format!("{end}:")).map(|(file, rest)| (format!("{file}{end}"), rest));
        let placed = own(".plot").filter(|(file, _)| file != ".plot" && !file.contains(':')).or_else(|| own(settings::FILE).filter(|(file, _)| file.strip_suffix(settings::FILE).is_some_and(|before| before.is_empty() || before.ends_with('/') && !before.contains([':', ' ']))));
        let placed = placed.and_then(|(file, rest)| {
            let (line, message) = rest.split_once(": ")?;
            Some((file, line.parse::<usize>().ok()?, message))
        });
        out.push(match placed {
            Some((file, line, message)) => json!({"file": if file == MAIN { main } else { &file }, "line": line, "text": message}),
            None => json!({"file": null, "line": null, "text": row.replace(MAIN, "the program")}),
        });
    }
    out
}

/// the files under other names than in the project
fn own_name<'a>(file: &'a str, main: &'a str) -> &'a str {
    if file == MAIN { main } else { file }
}

fn compiled(files: &Texts, main: &str) -> Answer {
    if notebook::is_notebook(files) {
        return Ok(match notebook::compiled(files) {
            Ok(done) => {
                let notes: Vec<Value> = done.notes().iter().filter_map(|m| mistakes(m, main).into_iter().next()).collect();
                json!({"count": done.page["cells"].as_object().map_or(0, |cells| cells.len()), "notebook": done.page, "notes": notes})
            }
            Err(Refused(said)) => json!({"mistakes": mistakes(&said, main)}),
        });
    }
    let made = || {
        let project = Project::new(files)?;
        let mut done = compile(&project)?;
        let graph = done.graph(&project, false)?;
        Ok((done, graph))
    };
    match made() {
        Ok((done, graph)) => Ok(told(done, graph, main)),
        Err(Refused(said)) => Ok(json!({"mistakes": mistakes(&said, main)})),
    }
}

/// a compiled program as the editor wants it
fn told(mut done: Compiled, graph: Object, main: &str) -> Value {
    let number: HashMap<&str, usize> = items(&graph).iter().filter_map(Value::as_object).enumerate().map(|(n, e)| (text_of(e, "id"), n + 1)).collect();
    let count = number.len();
    let mut places: indexmap::IndexMap<&str, indexmap::IndexMap<usize, (usize, usize)>> = Default::default();
    let mut ids: indexmap::IndexMap<Str, (&str, usize)> = Default::default();
    let mut many: HashMap<(&str, usize), usize> = HashMap::new();
    done.b.count.clear();
    for d in &done.decls {
        let key = done.b.key(d);
        let id = done.b.id(&key);
        let at = (own_name(&d.at.file, main), d.at.line);
        *many.entry(at).or_insert(0) += if d.at.used.is_some() { 2 } else { 1 };
        if let Some(&n) = number.get(&*id) {
            let place = places.entry(at.0).or_default().entry(at.1).or_insert((n, n));
            *place = (place.0.min(n), place.1.max(n));
            ids.insert(id, at);
        }
    }
    let of_file = |lines: indexmap::IndexMap<usize, (usize, usize)>| Value::Object(lines.into_iter().map(|(line, (a, z))| (line.to_string(), json!([a, z]))).collect());
    let places: Object = places.into_iter().map(|(file, lines)| (file.to_string(), of_file(lines))).collect();
    let ids: Object = ids.into_iter().map(|(id, at)| (id.to_string(), json!([at.0, at.1, many[&at] > 1]))).collect();
    let types: Object = done.types().into_iter().map(|(n, t)| {
        let params = t.params.map(|params| params.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        (n.to_string(), json!([t.what.word(), t.is_list, params]))
    }).collect();
    let files: BTreeSet<&str> = done.decls.iter().map(|d| &*d.at.file).chain([MAIN]).collect();
    let parts: Object = files.into_iter().map(|file| (own_name(file, main).to_string(), done.parts.cards(file).into())).collect();
    let plain = |notes: &[String]| {
        let mut seen = HashSet::new();
        notes.iter().filter(|m| seen.insert(*m)).filter_map(|m| mistakes(m, main).into_iter().next()).collect::<Vec<Value>>()
    };
    let (notes, warnings) = (plain(&done.notes), if count > 300 { plain(&done.slow) } else { vec![] });
    json!({
        "graph": graph, "count": count, "places": places, "ids": ids, "types": types, "parts": parts, "hidden": done.hidden, "notes": notes,
        "warnings": warnings,
    })
}

fn imported(graph: Object) -> Answer {
    let none = Texts::new();
    let mut made = take_over(&mut Project::new(&none)?, whole(graph), true, &HashMap::new())?;
    if made.wrong > 0 {
        return Err(Refused(made.wrong.to_string()).into());
    }
    // it works without the types, too
    if let Ok(typed) = types_into(&made.files, "") {
        made.files.extend(typed.into_iter().map(|(file, text, _)| (file.to_string(), text)));
    }
    Ok(told_files(made))
}

fn told_files(mut made: Imported) -> Value {
    made.files.sort_by(|a, _, b, _| a.split('/').cmp(b.split('/')));
    let files: Object = made.files.into_iter().map(|(name, text)| (name, text.into())).collect();
    json!({"files": files, "said": made.said.join("\n") + "\n"})
}

fn page_imported(page: &Value) -> Answer {
    let none = Texts::new();
    let made = notebook::take_page(&none, page.as_object().unwrap_or(&Object::new()), true, &|_| HashMap::new())?;
    if made.wrong > 0 {
        return Err(Refused(made.wrong.to_string()).into());
    }
    Ok(told_files(made))
}

fn tidied(text: &str, types: Option<bool>) -> Answer {
    Ok(json!({"text": roomy(|| Ok(retold(text, types, MAIN)))??}))
}

/// formulas copied out of Desmos, one a line, as Hotplot; left: how many had to stay latex
fn from_desmos(text: &str) -> Answer {
    let done = roomy(|| {
        let rows: Vec<String> = split_lines(strip(text)).into_iter().map(|row| with_index_braces(strip(row))).collect();
        let parts: Vec<_> = rows.iter().map(|row| split_define(row)).collect();
        let functions: Names = parts.iter().filter(|d| d.params.is_some()).filter_map(|d| d.name.clone()).collect();
        let trees: Vec<Tree> = parts.iter().map(|d| formula::parse(&d.body, &functions).unwrap_or_else(|| formula::raw(&d.body))).collect();
        let mut actions = Names::new();
        loop {
            let named = parts.iter().zip(&trees).filter_map(|(d, x)| Some((d.name.as_ref()?, x)));
            let more: Vec<Str> = named.filter(|(n, x)| !actions.contains(*n) && is_action(x, &actions)).map(|(n, _)| n.clone()).collect();
            if more.is_empty() {
                break;
            }
            actions.extend(more);
        }
        let plain = |n: &Str| Str::from(n.replace(['_', '{', '}'], ""));
        let mut out = vec![];
        for ((row, part), x) in rows.iter().zip(&parts).zip(&trees) {
            if row.is_empty() {
                out.push(String::new());
                continue;
            }
            let kind = match &part.name {
                None => Kind::Draw,
                Some(n) if actions.contains(n) => Kind::Action,
                Some(_) => Kind::Define,
            };
            let mut d = Decl::new(kind, &MAIN.into(), 1);
            d.name = part.name.as_ref().map(plain);
            d.body = Some(rename(x, &mut |n| plain(n)));
            d.params = part.params.as_ref().map(|params| params.iter().map(plain).collect());
            let said = write_one(&d, 0).map_err(Refused)?;
            out.push(tidy(&format!("{said}\n"), MAIN).map_or(said, |s| s.trim_end_matches('\n').into()));
        }
        let left = trees.iter().zip(&rows).filter(|(x, row)| matches!(***x, Node::Latex(_)) && !row.is_empty()).count();
        Ok((out.join("\n"), left))
    });
    let (text, left) = done?;
    Ok(json!({"text": text, "left": left}))
}

/// R_ound -> R_{o}und: Desmos reads an index without braces as one letter
fn with_index_braces(row: &str) -> String {
    let (mut out, mut letters, mut before) = (String::new(), row.chars().peekable(), ' ');
    while let Some(c) = letters.next() {
        out.push(c);
        let index = letters.peek().copied().filter(|n| c == '_' && before.is_ascii_alphabetic() && n.is_ascii_alphanumeric());
        before = c;
        if let Some(index) = index {
            out.push_str(&format!("{{{index}}}"));
            letters.next();
            before = index;
        }
    }
    out
}

fn words() -> Value {
    fn sorted<'a>(words: impl IntoIterator<Item = &'a str>) -> BTreeSet<&'a str> {
        words.into_iter().collect()
    }
    let signs = BUILTINS.iter().map(|w| (*w, w.to_string())).chain(SIGNS.iter().map(|(w, s)| (*w, s.to_string())));
    let signs: BTreeMap<&str, String> = signs.chain(GREEK.iter().map(|(w, s)| (*w, s.to_string()))).chain([("infty", "∞".to_string())]).collect();
    json!({
        "functions": sorted(BUILTINS.into_iter().chain(YIELDS).chain(OWN)),
        "yields": sorted(YIELDS),
        "hidden": sorted(FRAGILE.iter().map(|(n, ..)| *n)),
        "cards": about(),
        "options": sorted(all_options().into_iter().chain(["lower", "upper", "of", "period", "repeat"])),
        "values": sorted(WORDS),
        "colors": COLORS.iter().map(|(n, c)| (n.to_string(), Value::from(*c))).collect::<Object>(),
        "letters": letters(),
        "keywords": sorted(SYNTAX),
        "types": sorted(TYPES),
        "signs": signs,
    })
}
