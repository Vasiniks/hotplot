//! Changes made to the graph itself (a slider moved, a colour picked, a formula typed in Desmos), written back into the source.
//!
//! Only the declaration that changed is touched, and in it only what changed: comments and layout stay. After every change the
//! program is compiled again. If that doesn't give the graph that was asked for, the change is taken back and told instead.
use crate::build::{Compiled, Refused, compile, roomy};
use crate::declaration::{Decl, Kind};
use crate::formula::{Kind as Token, read, scan, split_define, with_braces};
use crate::graphs::{CONSTRUCTION, Makes, Params, Trees, is_truthy, items, items_mut, normal_state, object_of, say_ends, text_of};
use crate::importer::Taker;
use crate::json::{self, Object};
use crate::fragile::is_fragile;
use crate::names::{desmos, guess_object};
use crate::project::{Project, Texts};
use crate::python::strip;
use crate::shorten::shorten_all;
use crate::signs::{OBJECT, is_formula, read_greek, write_greek};
use crate::syntax::{Line, Mistake, is_reserved, is_syntax, lines_and_groups, lines_of, rows_in_texts, write_one};
use crate::tree::{Names, Str};
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const STEP: usize = 4;
const MAIN: &str = "main.plot";
const CANNOT: &str = "the code can't say this";

/// a file and a line in it
type At = (String, usize);
/// a program with one file changed: the file, its new text, the line of the declaration in it
type Attempt = (String, String, usize);
/// the ways a change could be written, each made when the ones before it were wrong
type Ways<'b> = Vec<Way<'b>>;
type Way<'b> = Box<dyn FnOnce() -> Attempt + 'b>;

/// A program with the graph it makes, and where in it each item stands
struct Source {
    files: Texts,
    /// {name in the graph: name in the source}
    names: HashMap<Str, Str>,
    graph: Object,
    items: IndexMap<Str, Object>,
    at: IndexMap<Str, At>,
    /// what the graph itself doesn't know: the titles of drawings
    titles: HashMap<Str, Option<Str>>,
    /// the items a line makes together with others
    shared: HashSet<Str>,
    said: Compiled,
}

fn by_id(state: &Object) -> IndexMap<Str, Object> {
    items(state).iter().filter_map(Value::as_object).map(|e| (text_of(e, "id").into(), e.clone())).collect()
}

/// a name of a file in a project
fn in_project<'a>(file: &'a str, main: &str) -> &'a str {
    if file == main { MAIN } else { file }
}

impl Source {
    fn new(files: Texts, main: &str) -> Result<Self, Refused> {
        let laid_out: Texts = files.iter().map(|(name, text)| (in_project(name, main).to_string(), text.clone())).collect();
        let project = Project::new(&laid_out)?;
        let mut said = compile(&project)?;
        let graph = said.graph(&project, false)?;
        said.b.count.clear();
        let (mut at, mut titles, mut many): (IndexMap<Str, At>, HashMap<_, _>, HashMap<At, usize>) = Default::default();
        for d in &said.decls {
            let place = (if &*d.at.file == MAIN { main.to_string() } else { d.at.file.to_string() }, d.at.line);
            let key = said.b.key(d);
            let id = said.b.id(&key);
            if d.is(Kind::Draw) || d.nameless {
                titles.insert(id.clone(), d.name.clone());
            }
            *many.entry(place.clone()).or_insert(0) += if d.at.used.is_some() { 2 } else { 1 };
            at.insert(id, place);
        }
        Ok(Source {
            files,
            names: said.b.names.iter().map(|(own, graph)| (graph.clone(), own.clone())).collect(),
            items: by_id(&graph),
            graph,
            shared: at.iter().filter(|(_, place)| many[*place] > 1).map(|(id, _)| id.clone()).collect(),
            at,
            titles,
            said,
        })
    }

    /// the type of what is defined at a place
    fn word(&self, file: &str, line: usize, main: &str) -> Option<String> {
        self.said.words_by_line(in_project(file, main)).remove(&line)
    }
}

fn all_lines(lines: &[Rc<Line>]) -> Vec<Rc<Line>> {
    lines.iter().flat_map(|x| std::iter::once(x.clone()).chain(all_lines(&x.under))).collect()
}

/// is a row empty or a comment? (not a ## note)
fn is_aside(row: &str) -> bool {
    let row = strip(row);
    row.is_empty() || row.starts_with('#') && !row.starts_with("##")
}

/// The rows of one declaration, in pieces: its head, the lines of its formula or steps, and its options
#[derive(Clone)]
struct Block {
    indent: usize,
    first: usize,
    last: usize,
    head: Vec<String>,
    body: Vec<String>,
    options: IndexMap<Str, Vec<String>>,
    /// the line of its last option, or its own
    options_end: usize,
}

/// why something can't be done: in the words for the one who changed the graph
enum Why {
    Said(String),
    Mistake(Mistake),
    /// there are no words for it
    Wordless,
}

impl From<Mistake> for Why {
    fn from(m: Mistake) -> Self {
        Why::Mistake(m)
    }
}

type Try<T> = Result<T, Why>;

fn why<T>(message: impl Into<String>) -> Try<T> {
    Err(Why::Said(message.into()))
}

fn owned(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| row.to_string()).collect()
}

impl Block {
    fn new(text: &str, line: usize) -> Try<Self> {
        let rows: Vec<&str> = text.split('\n').collect();
        let (lines, groups) = lines_and_groups(text, &"".into())?;
        let (every, texts) = (all_lines(&lines), rows_in_texts(&groups));
        let here = every.iter().position(|x| x.number == line).ok_or(Why::Wordless)?;
        let x = &every[here];
        // the last row that belongs to what stands before a line
        let end = |n: usize| {
            let mut last = every.get(n).map_or(rows.len(), |x| x.number - 1);
            while last > 1 && !texts.contains(&last) && is_aside(rows[last - 1]) {
                last -= 1;
            }
            last
        };
        let last = end(here + 1 + all_lines(&x.under).len());
        let until = x.under.first().map_or(last + 1, |x| x.number) - 1;
        let (mut options, mut body, mut n) = (IndexMap::new(), vec![], here + 1);
        for child in &x.under {
            let size = 1 + all_lines(&child.under).len();
            let piece = owned(&rows[child.number - 1..end(n + size).max(child.number)]);
            let word = child.tokens.first().filter(|t| child.is_option_by_sign() && t.is_name() && (!is_syntax(&t.text) || t.is_any(&["color", "step"])));
            match word {
                Some(word) => _ = options.insert(word.text.clone(), piece),
                None => body.extend(piece),
            }
            n += size;
        }
        let options_end = x.under.iter().rev().find(|x| x.is_option_by_sign()).map_or(line, |x| x.number);
        Ok(Block { indent: x.indent, first: line, last, head: owned(rows.get(line - 1..until).unwrap_or(&[])), body, options, options_end })
    }

    /// the block of a declaration as it would be written
    fn of(d: &Decl, indent: usize) -> Try<Self> {
        let mut block = Block::new(&written(d, 0)?, 1)?;
        let far = |rows: &mut Vec<String>| rows.iter_mut().filter(|row| !row.is_empty()).for_each(|row| row.insert_str(0, &" ".repeat(indent)));
        far(&mut block.head);
        far(&mut block.body);
        block.options.values_mut().for_each(far);
        Ok(block)
    }

    /// does: an action, whose options stand before what it does
    fn rows(&self, does: bool) -> Vec<String> {
        let options: Vec<String> = self.options.values().flatten().cloned().collect();
        if does { [&self.head[..], &options, &self.body].concat() } else { [&self.head[..], &self.body, &options].concat() }
    }
}

/// a declaration without what stands in it
fn written(d: &Decl, at: usize) -> Try<String> {
    let mut d = d.clone();
    if d.is(Kind::Folder) {
        d.items.clear();
    }
    write_one(&d, at).map_err(|_| Why::Wordless)
}

/// the new rows with the comment that stood behind the old one
fn with_note(old: &[String], mut new: Vec<String>) -> Vec<String> {
    if let [row] = old
        && let Some(note) = note_of(row)
        && let Some(first) = new.first_mut()
    {
        first.push_str(note);
    }
    new
}

/// "  # a note" at the end of a row, if no quotes stand in it
fn note_of(row: &str) -> Option<&str> {
    let starts = row.match_indices('#').map(|(at, _)| at).find(|&at| {
        row[..at].ends_with(crate::python::is_space) && !row[at + 1..].starts_with('#') && !row[at..].contains('"')
    })?;
    Some(&row[row[..starts].trim_end_matches(crate::python::is_space).len()..])
}

/// "    point P = ..." -> ("    ", "point ", "P = ...")
fn head_parts(row: &str) -> (&str, &str, &str) {
    let indent = row.len() - row.trim_start_matches(' ').len();
    let (mut at, mut end) = (indent, indent);
    loop {
        let size = row[at..].bytes().take_while(u8::is_ascii_lowercase).count();
        let is_word = matches!(&row[at..at + size], "draw" | "var" | "fcn" | "num" | "number" | "numbers" | "list" | "point" | "points" | "color" | "colors" | "shape" | "shapes");
        let rest = &row[at + size..];
        let after = rest.trim_start_matches(' ');
        if !is_word || after.len() == rest.len() || after.starts_with(|c: char| crate::python::is_space(c) || matches!(c, '=' | ':' | '(')) || after.is_empty() {
            return (&row[..indent], &row[indent..end], &row[end..]);
        }
        at = row.len() - after.len();
        end = at;
    }
}

/// the graph with what Desmos leaves out of a slider
fn filled(mut state: Object) -> Object {
    items_mut(&mut state).for_each(say_ends);
    if let Some(Value::Object(ticker)) = state.get_mut("expressions").and_then(|x| x.get_mut("ticker"))
        && !text_of(ticker, "handlerLatex").is_empty()
        && text_of(ticker, "minStepLatex").is_empty()
    {
        ticker.insert("minStepLatex".into(), "0".into());
    }
    state
}

/// the same, where nothing, no and an empty text are one
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    if let (Some(Value::Object(a)), Some(Value::Object(b))) = (a, b) {
        return a.keys().chain(b.keys()).all(|k| same(a.get(k), b.get(k)));
    }
    let (a, b) = (a.unwrap_or(&Value::Null), b.unwrap_or(&Value::Null));
    json::equal(a, b) || !is_truthy(Some(a)) && !is_truthy(Some(b))
}

fn differs(a: &Object, b: &Object, key: &str) -> bool {
    let of = |o: &Object| o.get(key).cloned().unwrap_or(Value::Null);
    !json::equal(&of(a), &of(b))
}

fn ticker_of(state: &Object) -> Object {
    state.get("expressions").and_then(|x| x.get("ticker")).and_then(Value::as_object).cloned().unwrap_or_default()
}

const TICKER: [&str; 2] = ["handlerLatex", "minStepLatex"];

/// {id: declaration} of a graph
fn declarations(taker: &mut Taker) -> Result<HashMap<Str, Decl>, Refused> {
    let mut found: IndexMap<Str, Decl> = IndexMap::new();
    for e in &taker.items() {
        if let Some((d, ..)) = taker.declaration(e) {
            found.insert(text_of(e, "id").into(), d);
        }
    }
    found.extend(taker.ticker().map(|d| ("ticker".into(), d)));
    let (ids, mut decls): (Vec<Str>, Vec<Decl>) = found.into_iter().unzip();
    shorten_all(&mut decls, &mut []).map_err(Refused)?;
    Ok(ids.into_iter().zip(decls).collect())
}

/// {name in the graph: name in the source}, also for what is new there: a whole graph taken over may get nicer names, a line written
/// back has to make just the name it has
fn exact_names(state: &Object, names: &HashMap<Str, Str>) -> HashMap<Str, Str> {
    let mut out = names.clone();
    let mut taken: HashSet<Str> = names.values().cloned().collect();
    let (mut objects, mut params) = (Trees::new(), Params::new());
    for d in items(state).iter().filter_map(Value::as_object).map(|e| split_define(text_of(e, "latex"))) {
        if let Some(n) = d.name.filter(|n| n.starts_with(OBJECT)) {
            params.extend(d.params.map(|own| (n.clone(), own)));
            objects.insert(n, read(&d.body, &Names::new()));
        }
    }
    for e in items(state).iter().filter_map(Value::as_object) {
        let Some(n) = split_define(text_of(e, "latex")).name.filter(|n| !out.contains_key(n)) else { continue };
        let mut own = Str::from(n.replace("_{", "").replace('}', ""));
        let object = objects.get(&n);
        if let Some(x) = object {
            let what = match object_of(x, &objects, &params, &[]) {
                _ if params.contains_key(&n) => "move",
                Some(Makes::Is(what)) => what,
                _ => "object",
            };
            own = guess_object(&n, what).into(); // a new object: point12
        }
        if (object.is_some() || desmos(&own) == n) && !is_reserved(&own) && !is_fragile(&own) && taken.insert(own.clone()) {
            out.insert(n, own);
        }
    }
    out
}

/// {address: (file, data)}
type Pictures = IndexMap<String, (String, String)>;

struct Back<'a> {
    main: &'a str,
    source: Source,
    before: Object,
    after: Object,
    was: IndexMap<Str, Object>,
    now: IndexMap<Str, Object>,
    /// the graph as it is now, with its formulas in one spelling
    normal: IndexMap<Str, Object>,
    normal_ticker: Object,
    /// what the items were, and what they are now
    told: [HashMap<Str, Decl>; 2],
    pictures: Pictures,
    ids: IndexMap<Str, Str>,
    left: Vec<Value>,
    lines: Vec<Value>,
}

impl<'a> Back<'a> {
    fn new(files: Texts, main: &'a str, before: Object, after: Object) -> Result<Self, Refused> {
        let source = Source::new(files, main)?;
        let (before, after) = (filled(before), filled(after));
        let mut pictures: Pictures = Pictures::new();
        for (name, address) in &source.files {
            if let Some(file) = name.strip_prefix("pictures/") {
                pictures.insert(address.clone(), (file.into(), String::new()));
            }
        }
        let none = Texts::new();
        let project = Project::new(&none)?;
        let mut told = |state: &Object| {
            let mut taker = Taker::new(&project, state.clone(), exact_names(state, &source.names))?;
            taker.pictures = std::mem::take(&mut pictures); // a new picture gets a name that is still free
            let told = declarations(&mut taker)?;
            pictures = taker.pictures;
            Ok::<_, Refused>(told)
        };
        let told = [told(&before)?, told(&after)?];
        let normal = normal_state(&after, None);
        Ok(Back {
            main,
            was: by_id(&before),
            now: by_id(&after),
            normal: by_id(&normal),
            normal_ticker: ticker_of(&normal),
            told,
            pictures,
            source,
            before,
            after,
            ids: IndexMap::new(),
            left: vec![],
            lines: vec![],
        })
    }

    fn work(&mut self) {
        // the folder of a construction stands in the code when there is something in it
        let changes: Vec<(Str, Option<bool>)> = self.now.iter().filter(|(id, _)| ***id != *CONSTRUCTION).filter_map(|(id, e)| {
            let Some(was) = self.was.get(id) else { return Some((id.clone(), None)) };
            let changed = e.keys().chain(was.keys()).filter(|k| differs(e, was, k)).collect::<IndexSet<_>>();
            // Some(true): it only moved to another folder
            if changed.is_empty() { None } else { Some((id.clone(), Some(changed.iter().all(|k| *k == "folderId")))) }
        }).collect();
        for (id, change) in changes {
            match change {
                None => self.attempt(&id, Back::add),
                Some(false) => self.attempt(&id, Back::change),
                Some(true) => self.left.push(json!({"id": &*id, "why": "it moved to another folder; the code keeps its own order"})),
            }
        }
        let mut late = self.objects_left();
        while !late.is_empty() {
            // an object can come when what it needs stands there: that may be further down
            self.left.retain(|x| !late.iter().any(|id| x["id"] == **id));
            for id in &late {
                self.attempt(id, Back::add);
            }
            let tried = late.len();
            late = self.objects_left();
            if late.len() == tried {
                break;
            }
        }
        let mut gone: Vec<Str> = self.was.keys().filter(|id| !self.now.contains_key(*id) && ***id != *CONSTRUCTION).cloned().collect();
        let before = self.left.len();
        while !gone.is_empty() {
            // a point can go when what needs it has gone
            for id in &gone {
                self.attempt(id, |back, id| {
                    let (file, mut line) = back.place(id)?;
                    if text_of(&back.was[id], "folderId") == CONSTRUCTION
                        && let Some((_, heading)) = back.source.at.get(CONSTRUCTION).filter(|(there, _)| *there == file)
                        && back.is_only_one(&file, *heading)
                    {
                        line = *heading; // the last one in it
                    }
                    let new = back.cut(&file, line)?;
                    Ok(vec![Box::new(|| new)])
                });
            }
            let still: Vec<Str> = self.left[before..].iter().filter_map(|x| Some(x["id"].as_str()?.into())).collect();
            if still.is_empty() || still.len() == gone.len() {
                break;
            }
            gone = still;
            self.left.truncate(before);
        }
        let (was, now) = (ticker_of(&self.before), ticker_of(&self.after));
        if TICKER.iter().any(|k| differs(&was, &now, k)) {
            self.attempt("ticker", Back::ticker);
        }
    }

    /// new objects of a construction that could not be written
    fn objects_left(&self) -> Vec<Str> {
        let ids = self.left.iter().filter_map(|x| x["id"].as_str());
        ids.filter(|id| !self.was.contains_key(*id) && self.now.get(*id).is_some_and(|e| text_of(e, "folderId") == CONSTRUCTION)).map(Str::from).collect()
    }

    /// the program with one file changed, and the pictures that speaks of
    fn with(&self, file: &str, text: &str) -> Result<Source, Refused> {
        let mut files = self.source.files.clone();
        for (address, (name, _)) in &self.pictures {
            if text.contains(&format!("\"pictures/{name}\"")) {
                files.insert(format!("pictures/{name}"), address.clone());
            }
        }
        files.insert(file.into(), text.into());
        Source::new(files, self.main)
    }

    /// one change, in the ways it could be written; the first that gives the right graph stays
    fn attempt(&mut self, id: &str, ways: impl for<'b> Fn(&'b Self, &str) -> Try<Ways<'b>>) {
        let (mut reason, mut right) = (CANNOT.to_string(), None);
        match ways(self, id) {
            Ok(ways) => {
                for way in ways {
                    let (file, text, line) = way();
                    let new = match self.with(&file, &text) {
                        Ok(new) => new,
                        Err(Refused(said)) => {
                            let first = said.split('\n').next().unwrap_or("");
                            reason = first.strip_prefix("main.plot:").map_or(first.into(), |rest| format!("line {rest}"));
                            continue;
                        }
                    };
                    match self.wrong(id, &new, &(file.clone(), line)) {
                        Ok(mine) => {
                            right = Some((new, mine, json!([file, line])));
                            break;
                        }
                        Err(wrong) => reason = wrong,
                    }
                }
            }
            Err(Why::Said(said)) => reason = said,
            Err(Why::Mistake(m)) => reason = m.message,
            Err(Why::Wordless) => {}
        }
        let Some((new, mine, place)) = right else { return self.left.push(json!({"id": id, "why": reason})) };
        self.ids.extend(mine.filter(|mine| **mine != *id).map(|mine| (id.into(), mine)));
        self.source = new;
        self.lines.push(place);
    }

    /// Ok when the program makes what the graph shows and everything else is as before: the id it gives the item
    fn wrong(&self, id: &str, new: &Source, at: &At) -> Result<Option<Str>, String> {
        let old = &self.source;
        let all_same = |a: &IndexMap<Str, Object>, b: &IndexMap<Str, Object>, mine: Option<&Str>, but: &str| {
            let is_same = |(k, e): (&Str, &Object)| b.get(k).is_some_and(|other| json::equal_objects(e, other));
            let a = || a.iter().filter(|(k, _)| Some(*k) != mine && ***k != *CONSTRUCTION);
            let b_len = b.keys().filter(|k| ***k != *but && ***k != *CONSTRUCTION).count();
            a().count() == b_len && a().all(|(k, e)| **k != *but && is_same((k, e)))
        };
        if id == "ticker" {
            let made = ticker_of(&normal_state(&new.graph, None));
            let is_right = TICKER.iter().all(|k| same(made.get(*k), self.normal_ticker.get(*k))) && all_same(&new.items, &old.items, None, "");
            return if is_right { Ok(None) } else { Err("the code can't say this ticker".into()) };
        }
        let mine = new.at.iter().find(|(k, place)| *place == at && !new.shared.contains(*k) && self.now.contains_key(id)).map(|(k, _)| k.clone());
        if !all_same(&new.items, &old.items, mine.as_ref(), id) {
            return Err("it would change other parts of the graph".into());
        }
        let Some(now) = self.now.get(id) else { return Ok(None) };
        let Some(mine) = mine.filter(|mine| new.items.contains_key(mine)) else { return Err(CANNOT.into()) };
        let mut made = by_id(&normal_state(&new.graph, None)).shift_remove(&mine).unwrap_or_default();
        say_ends(&mut made);
        let (want, was) = (&self.normal[id], self.was.get(id));
        let fields: IndexSet<&String> = want.keys().chain(was.into_iter().flat_map(|was| was.keys())).collect();
        let is_asked = |k: &str| !matches!(k, "id" | "folderId") && match was {
            Some(was) => differs(now, was, k),
            None => matches!(k, "type" | "latex" | "title" | "text" | "hidden" | "slider"),
        };
        let is_lost = |k: &&&String| is_asked(k) && !same(made.get(**k), want.get(**k)) && !self.is_unseen(id, k);
        let lost: Vec<&str> = fields.iter().filter(is_lost).map(|k| k.as_str()).collect();
        if lost.is_empty() { Ok(Some(mine)) } else { Err(format!("the code can't say its {}", lost.join(", "))) }
    }

    /// how something looks that isn't drawn
    fn is_unseen(&self, id: &str, field: &str) -> bool {
        let Some(d) = self.told[1].get(id) else { return false };
        let is_hidden = field == "hidden" && is_truthy(self.now[id].get("hidden"));
        let looks = !matches!(field, "latex" | "slider" | "clickableInfo" | "label" | "showLabel");
        matches!(d.kind, Kind::Define | Kind::Action) && !d.shown && !is_hidden && looks
    }

    fn place(&self, id: &str) -> Try<At> {
        let Some((file, line)) = self.source.at.get(id) else { return why("no line of the code makes it") };
        if self.source.shared.contains(id) {
            return why(format!("line {line} makes it together with other things"));
        }
        Ok((file.clone(), *line))
    }

    fn change(&self, id: &str) -> Try<Ways<'_>> {
        let (file, line) = self.place(id)?;
        // with its title, which the graph doesn't know; what has got a name of its own needs none
        let titled = |d: &Decl| {
            let title = self.source.titles.get(id).unwrap_or(&d.name);
            let has_title = d.is(Kind::Draw) || d.nameless && title.as_ref().is_some_and(|title| !title.is_empty());
            Decl { name: if has_title { title.clone() } else { d.name.clone() }, ..d.clone() }
        };
        match (self.told[0].get(id), self.told[1].get(id)) {
            (Some(old), Some(new)) => self.patched(&file, line, &titled(old), &titled(new)),
            _ => why(CANNOT),
        }
    }

    fn ticker(&self, _: &str) -> Try<Ways<'_>> {
        let (old, new) = (self.told[0].get("ticker"), self.told[1].get("ticker"));
        if let (None, Some(new)) = (old, new) {
            let text = self.source.files[self.main].trim_end_matches('\n');
            let way = (self.main.into(), format!("{text}\n\n{}\n", written(new, 0)?), text.matches('\n').count() + 3);
            return Ok(vec![Box::new(|| way)]);
        }
        for (file, text) in self.source.files.iter().filter(|(file, _)| file.ends_with(".plot")) {
            let lines = lines_of(text, &file.as_str().into())?;
            let Some(x) = lines.iter().find(|x| x.starts("ticker") || x.starts("every")) else { continue };
            return match (old, new) {
                (Some(old), Some(new)) => self.patched(file, x.number, old, new),
                _ => {
                    let way = self.cut(file, x.number)?;
                    Ok(vec![Box::new(|| way)])
                }
            };
        }
        why("the code has no ticker")
    }

    fn patched(&self, file: &str, line: usize, old: &Decl, new: &Decl) -> Try<Ways<'_>> {
        let text = &self.source.files[file];
        let mut block = Block::new(text, line)?;
        let (a, b) = (Block::of(old, block.indent)?, Block::of(new, block.indent)?);
        if new.is(Kind::Folder) {
            // what is in it stays where it is
            let rows: Vec<&str> = text.split('\n').take(block.options_end).collect();
            block = Block::new(&rows.join("\n"), line)?;
        }
        let words: IndexSet<&Str> = a.options.keys().chain(b.options.keys()).collect();
        // what went without saying doesn't for another kind
        let is_other = |k: &Str, block: &Block| old.kind != new.kind && !block.options.contains_key(k);
        for k in words {
            if a.options.get(k) == b.options.get(k) && !is_other(k, &block) {
                continue;
            }
            match b.options.get(k) {
                Some(new) => {
                    let new = with_note(block.options.get(k).map_or(&[], |rows| rows), new.clone());
                    block.options.insert(k.clone(), new);
                }
                // what is hidden now keeps its color for later
                None if old.shown && new.is(Kind::Define) && !new.shown => {}
                None => _ = block.options.shift_remove(k),
            }
        }
        let does = matches!(new.kind, Kind::Action | Kind::Every);
        if (&a.head, &a.body) == (&b.head, &b.body) {
            let way = self.put(file, &block, does);
            return Ok(vec![Box::new(|| way)]);
        }
        let above = block.head.clone();
        let (pad, said, _) = head_parts(above.first().map_or("", |row| row));
        let (pad, said, plain) = (pad.to_string(), said.to_string(), head_parts(&b.head[0]).2.to_string());
        block.body = b.body.clone();
        let mut with_word = move |word: &str, file: &str| {
            let first = std::iter::once(format!("{pad}{word}{plain}")).chain(b.head[1..].iter().cloned());
            block.head = with_note(&above, first.collect());
            self.put(file, &block, does)
        };
        if old.is(Kind::Draw) && new.is(Kind::Define) {
            // it has got a name: a type in front, too
            let bare = with_word("", file);
            let typed = self.word_with(file, &bare.1, line).map(|word| with_word(&format!("{word} "), file));
            return Ok(typed.into_iter().chain([bare]).map(|way| Box::new(|| way) as Way).collect());
        }
        let as_it_is = with_word(&said, file);
        let mut out: Ways = vec![Box::new(|| as_it_is)];
        if !said.is_empty() {
            // a number has become a list: another word in front
            let file = file.to_string();
            out.push(Box::new(move || {
                let bare = with_word("", &file);
                let word = self.word_with(&file, &bare.1, line);
                word.map_or(bare, |word| with_word(&format!("{word} "), &file))
            }));
        }
        Ok(out)
    }

    /// the type of what a line defines in a program with one file changed
    fn word_with(&self, file: &str, text: &str, line: usize) -> Option<String> {
        let mut files = self.source.files.clone();
        files.insert(file.into(), text.into());
        Source::new(files, self.main).ok()?.word(file, line, self.main)
    }

    fn put(&self, file: &str, block: &Block, does: bool) -> Attempt {
        let rows: Vec<&str> = self.source.files[file].split('\n').collect();
        let new = [&owned(&rows[..block.first - 1])[..], &block.rows(does), &owned(&rows[block.last.min(rows.len())..])].concat();
        (file.into(), new.join("\n"), block.first)
    }

    /// does one line stand under this one, and nothing else?
    fn is_only_one(&self, file: &str, heading: usize) -> bool {
        let lines = lines_of(&self.source.files[file], &"".into()).unwrap_or_default();
        all_lines(&lines).iter().any(|x| x.number == heading && x.under.len() == 1)
    }

    fn cut(&self, file: &str, line: usize) -> Try<Attempt> {
        let text = &self.source.files[file];
        let (block, mut rows) = (Block::new(text, line)?, text.split('\n').collect::<Vec<_>>());
        let is_empty = |row: Option<&&str>| row.is_some_and(|row| strip(row).is_empty());
        let mut after = block.last;
        if is_empty(rows.get(after)) && (block.first < 2 || is_empty(rows.get(block.first - 2))) {
            after += 1;
        }
        rows.drain(block.first - 1..after);
        Ok((file.into(), rows.join("\n"), block.first))
    }

    fn add(&self, id: &str) -> Try<Ways<'_>> {
        let e = &self.now[id];
        if text_of(e, "type") == "expression" && text_of(e, "latex").trim_matches(['\\', ' ']).is_empty() {
            return why("it is empty");
        }
        let Some(d) = self.told[1].get(id) else { return why(CANNOT) };
        let folder = text_of(e, "folderId");
        let home = self.ids.get(folder).map_or(folder, |own| own);
        let mut above: Option<&Str> = None; // the nearest item above it that stands in the code by itself
        for (k, other) in self.now.iter().take_while(|(k, _)| ***k != *id) {
            let own = self.ids.get(k).unwrap_or(k);
            let is_near = text_of(other, "folderId") == folder || **k == *folder || home.is_empty() && text_of(other, "type") == "folder";
            if is_near && self.source.at.contains_key(own) && !self.source.shared.contains(own) {
                above = Some(own);
            }
        }
        let is_home = above.is_some_and(|above| **above == *home);
        let (file, mut at, mut indent) = match above {
            Some(above) => {
                let (file, line) = &self.source.at[above];
                let block = Block::new(&self.source.files[file], *line)?;
                if is_home { (&**file, block.options_end, block.indent + STEP) } else { (&**file, block.last, block.indent) }
            }
            None => {
                let text = &self.source.files[self.main];
                let many = text.trim_end_matches('\n').split('\n').count();
                (self.main, if strip(text).is_empty() { 0 } else { many }, 0)
            }
        };
        let mut rows: Vec<&str> = self.source.files[file].split('\n').collect();
        if home == CONSTRUCTION && !self.source.at.contains_key(home) {
            rows.truncate(at); // its first object
            rows.extend((at > 0).then_some(""));
            rows.push("construction");
            (at, indent) = (rows.len(), STEP);
        }
        let said = written(d, indent)?;
        let new: Vec<&str> = said.split('\n').collect();
        let is_deep = |row: &str| row.trim_start_matches(' ').starts_with('#') || row.len() - row.trim_start_matches(crate::python::is_space).len() >= 5;
        let is_tall = new.len() > 1 || matches!(d.kind, Kind::Folder | Kind::Note) || at > 0 && is_deep(rows[at - 1]);
        let is_written = |row: Option<&&str>| row.is_some_and(|row| !strip(row).is_empty());
        let gap = at > 0 && is_written(rows.get(at - 1)) && is_tall && above.map_or("", |above| above) != home;
        let tail = is_written(rows.get(at)) && is_tall;
        let line = at + usize::from(gap) + 1;
        let with_head = |head: String| {
            let mut out = owned(&rows[..at]);
            out.extend(gap.then(String::new));
            out.push(head);
            out.extend(owned(&new[1..]));
            out.extend(tail.then(String::new));
            out.extend(if at < rows.len() { owned(&rows[at..]) } else { vec![String::new()] });
            (file.to_string(), out.join("\n"), line)
        };
        let (pad, _, plain) = head_parts(new[0]);
        let word = self.word_with(file, &with_head(format!("{pad}{plain}")).1, line).filter(|word| word != "action" && !word.is_empty());
        let ways = word.map(|word| with_head(format!("{pad}{word} {plain}"))).into_iter().chain([with_head(new[0].into())]);
        Ok(ways.map(|way| Box::new(|| way) as Way).collect())
    }
}

/// the names of a formula, one after the other, each with what it becomes
fn names_through(latex: &str, new: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let (latex, mut out, mut at) = (read_greek(latex), String::new(), 0);
    while at < latex.len() {
        let found = scan(&latex, at);
        let end = found.map_or_else(|| at + latex[at..].chars().next().map_or(1, char::len_utf8), |(_, end)| end);
        let text = &latex[at..end];
        let name = found.filter(|(kind, _)| matches!(kind, Token::Name | Token::Letter)).and_then(|_| new(&with_braces(text)));
        out.push_str(name.as_deref().unwrap_or(text));
        at = end;
    }
    write_greek(&out)
}

/// {name: name}, as Desmos writes them
type Renames = IndexMap<String, String>;

/// a graph, or a part of one, with other names in its formulas
fn with_names(x: &Value, new: &Renames, key: &str) -> Value {
    match x {
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), with_names(v, new, k))).collect::<Object>().into(),
        Value::Array(a) => a.iter().map(|v| with_names(v, new, key)).collect(),
        Value::String(s) if key == "label" => {
            let mut s = s.clone();
            for (a, b) in new {
                let (a, b) = (write_greek(a), write_greek(b));
                let plain = |n: &str| n.replace(['{', '}'], ""); // ${s_ize} there
                s = s.replace(&format!("${{{a}}}"), &format!("${{{b}}}")).replace(&format!("${{{}}}", plain(&a)), &format!("${{{}}}", plain(&b)));
            }
            s.into()
        }
        Value::String(s) if is_formula(key) => names_through(s, &mut |n| new.get(n).cloned()).into(),
        x => x.clone(),
    }
}

/// the names in the formulas of a graph
fn names_of(x: &Value, key: &str, found: &mut HashSet<String>) {
    match x {
        Value::Object(o) => o.iter().for_each(|(k, v)| names_of(v, k, found)),
        Value::Array(a) => a.iter().for_each(|v| names_of(v, key, found)),
        Value::String(s) if is_formula(key) => _ = names_through(s, &mut |n| {
            found.insert(n.into());
            None
        }),
        _ => {}
    }
}

/// a program with other names in it; comments stay
fn renamed_text(text: &str, own: &HashMap<Str, Str>) -> String {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let new = |n: &str| own.get(n).map_or(n, |own| &**own).to_string();
    let (mut out, mut rest, mut before) = (String::new(), text, ' ');
    while let Some(c) = rest.chars().next() {
        let size = match c {
            '"' => {
                let (mut size, mut is_escaped) = (0, false);
                for (at, c) in rest.char_indices().skip(1) {
                    match c {
                        _ if is_escaped && c != '\n' => is_escaped = false,
                        '\\' => is_escaped = true,
                        '\n' => break,
                        '"' => {
                            size = at + 1;
                            break;
                        }
                        _ => {}
                    }
                }
                let (mut quoted, mut done) = (&rest[..size], String::new());
                while let Some(at) = quoted.find("${").into_iter().chain(quoted.find("$[")).min() {
                    done.push_str(&quoted[..at + 2]);
                    quoted = &quoted[at + 2..];
                    let long = quoted.find(|c| !is_word(c)).unwrap_or(quoted.len());
                    let is_name = quoted[long..].starts_with(if done.ends_with('{') { '}' } else { ']' });
                    done += &if is_name { new(&quoted[..long]) } else { quoted[..long].into() };
                    quoted = &quoted[long..];
                }
                out += &(done + quoted);
                size
            }
            '#' => {
                let size = rest.find('\n').unwrap_or(rest.len());
                out += &rest[..size];
                size
            }
            c if c.is_alphabetic() && !is_word(before) && before != '.' => {
                let size = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
                out += &new(&rest[..size]);
                size
            }
            _ => 0,
        };
        let size = if size == 0 {
            out.push(c);
            c.len_utf8()
        } else {
            size
        };
        before = rest[..size].chars().next_back().unwrap_or(' ');
        rest = &rest[size..];
    }
    out
}

/// what was renamed before the rest is written back
struct Renamed {
    files: Texts,
    before: Object,
    after: Object,
    ids: IndexMap<Str, Str>,
    lines: Vec<Value>,
}

/// Names that were changed everywhere in the graph are changed in the program at once: one line after the other can't be right.
/// The graphs come as if the program had always had the new names. None: there is nothing like that.
fn renamed(files: &Texts, main: &str, before: &Object, after: &Object) -> Result<Option<Renamed>, Refused> {
    let (was, now) = (by_id(before), by_id(after));
    let head = |e: Option<&Object>| e.and_then(|e| split_define(text_of(e, "latex")).name);
    let mut pairs: IndexMap<String, Option<(String, Str)>> = IndexMap::new();
    for (id, e) in &now {
        if let (Some(a), Some(b)) = (head(was.get(id)), head(Some(e)))
            && a != b
        {
            let is_new = !pairs.contains_key(&*a);
            pairs.insert(a.to_string(), is_new.then(|| (b.to_string(), id.clone())));
        }
    }
    if pairs.is_empty() {
        return Ok(None);
    }
    let [mut there, mut here] = [HashSet::new(), HashSet::new()];
    names_of(before.get("expressions").unwrap_or(&Value::Null), "", &mut there);
    names_of(after.get("expressions").unwrap_or(&Value::Null), "", &mut here);
    let pairs: IndexMap<String, (String, Str)> = pairs.into_iter().filter_map(|(a, x)| x.filter(|x| !here.contains(&a) && !there.contains(&x.0)).map(|x| (a, x))).collect();
    if pairs.is_empty() || pairs.values().map(|x| &x.0).collect::<HashSet<_>>().len() < pairs.len() {
        return Ok(None);
    }
    let old = Source::new(files.clone(), main)?;
    let (none, mut own) = (Texts::new(), HashMap::new());
    let project = Project::new(&none)?;
    let mut taker = Taker::new(&project, after.clone(), exact_names(after, &old.names))?;
    for (a, (_, id)) in &pairs {
        if let Some((d, ..)) = taker.declaration(&now[id])
            && let (Some(was), Some(is)) = (old.names.get(&**a), d.name)
        {
            own.insert(was.clone(), is);
        }
    }
    let files: Texts = files.iter().map(|(f, text)| (f.clone(), if f.ends_with(".plot") { renamed_text(text, &own) } else { text.clone() })).collect();
    let Ok(new) = Source::new(files.clone(), main) else { return Ok(None) };
    if old.at.len() != new.at.len() {
        return Ok(None);
    }
    let ids: HashMap<&Str, &Str> = old.at.keys().zip(new.at.keys()).collect();
    let latex: Renames = pairs.iter().map(|(a, (b, _))| (a.clone(), b.clone())).collect();
    let moved = |g: &Object| {
        let mut g = match with_names(&Value::Object(g.clone()), &latex, "") { Value::Object(g) => g, _ => Object::new() };
        for e in items_mut(&mut g) {
            for key in ["id", "folderId"] {
                if let Some(new) = ids.get(&Str::from(text_of(e, key))).filter(|_| e.contains_key(key)) {
                    e.insert(key.into(), (&***new).into());
                }
            }
        }
        g
    };
    if !json::equal(&normal_state(&moved(&old.graph), None).into(), &normal_state(&new.graph, None).into()) {
        return Ok(None);
    }
    Ok(Some(Renamed {
        before: moved(before),
        after: moved(after),
        lines: pairs.values().filter_map(|(_, id)| old.at.get(id)).map(|(file, line)| json!([file, line])).collect(),
        ids: old.at.keys().zip(new.at.keys()).filter(|(a, b)| a != b).map(|(a, b)| (a.clone(), b.clone())).collect(),
        files,
    }))
}

/// files: {name: text}; before and after: the graph as Desmos had it when the program was loaded, and as it is now.
/// {"files", "ids": {id in the graph: the id the program gives it now}, "left": [{"id", "why"}], "lines": [[file, line]]}
pub fn write_back(files: Texts, main: &str, before: Object, after: Object) -> Result<Value, Refused> {
    roomy(|| {
        let first = renamed(&files, main, &before, &after)?;
        let (mut early, mut lines) = (IndexMap::new(), vec![]);
        let mut back = match first {
            None => Back::new(files, main, before, after)?,
            Some(first) => {
                (early, lines) = (first.ids, first.lines);
                Back::new(first.files, main, first.before, first.after)?
            }
        };
        back.work();
        if !early.is_empty() {
            let in_graph: HashMap<Str, Str> = early.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
            for (id, own) in std::mem::take(&mut back.ids) {
                early.insert(in_graph.get(&id).unwrap_or(&id).clone(), own);
            }
            back.ids = early;
            for x in &mut back.left {
                if let Some(id) = x["id"].as_str().and_then(|id| in_graph.get(&Str::from(id))) {
                    x["id"] = (&**id).into();
                }
            }
            let more: Vec<Value> = back.lines.iter().filter(|x| !lines.contains(x)).cloned().collect();
            back.lines = [lines, more].concat();
        }
        let files: Object = back.source.files.into_iter().map(|(name, text)| (name, text.into())).collect();
        let ids: Object = back.ids.into_iter().map(|(id, own)| (id.to_string(), (&*own).into())).collect();
        Ok(json!({"files": files, "ids": ids, "left": back.left, "lines": back.lines}))
    })
}
