//! A graph -> the source of a project.
//!
//! A new project gets a source with the names the graph has (R_{oundMoney} -> roundMoney), one file per folder of the graph.
//! One that has a project.json and a names.txt (names.rs) gets those names and folders; what they leave out is told.
//! Building the result gives the graph back exactly; that is checked at the end.
use crate::arrange::{Arranger, Dot, Slot, each_slot};
use crate::build::{without_page, Builder, Refused, compile_with, field_of, is_complex, roomy};
use crate::bytes::{base64, from_base64, sha1_hex};
use crate::check::{Actions, is_free, rings, sets_of};
use crate::declaration::{Decl, Field, Fields, Kind, Var};
use crate::differ::differences;
use crate::formula::{raw, read, show, split_define};
use crate::fragile::is_fragile;
use crate::graphs::{CONSTRUCTION, FORMULAS, Kinds, MOVES, Makes, ONLY_THERE, Product, SURFACE, functions, is_odd, is_truthy, items, labels, letters, object_of, picture_in, product, spots, text_of, ticker_spots, tint};
use crate::json::{self, Object, dump, dump_ascii, dump_indented};
use crate::load::load;
use crate::parts::all_of;
use crate::names::{NameTable, Place, desmos, guess, guess_local, guess_object};
use crate::project::{Memory, Project, Texts, data_address};
use crate::python::repr;
use crate::settings;
use crate::signs::{OBJECT, write_objects};
use crate::shorten::{sayable, shorten_all};
use crate::short::{actions_of, expand_all};
use crate::steps::{endless, late};
use crate::syntax::{self, BUILTINS, COLORS, RANGES, is_block, is_reserved, write, yields};
use crate::texts::{in_note, to_braces};
use crate::tree::{self, Bound, Names, Node, Piece, Str, Tree, any, bound_in, called, each, is_action, is_constant, name, names_in, num, rename, sum_of, transposed, word};
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::iter::once;

type Result<T> = std::result::Result<T, Refused>;

/// so many items fit in main.plot
const SMALL: usize = 60;
/// where a project without a table of names keeps what stands before the first folder
const START: &str = "01-start.plot";

/// what the source calls a property of Desmos
fn option_of(field: &str) -> &str {
    ["color", "hideFromStudents", "showInFront"].into_iter().find(|option| field_of(option) == field).unwrap_or(field)
}

/// a formula: (its name, its parameters, what it is)
type Body = (Option<Str>, Option<Vec<Str>>, Tree);

/// a declaration, what memory.json knows it by, and what that notes beyond the id
pub type Taken = (Decl, Str, Object);

/// One graph being taken over
pub struct Taker<'a> {
    project: &'a Project<'a>,
    table: Option<NameTable>,
    /// {name in the graph: its name in a source that is already there}
    known: HashMap<Str, Str>,
    /// ids of what is kept as Desmos has it: rows, pictures, "ticker"
    plain: HashSet<Str>,
    pub state: Object,
    /// its functions
    fns: Names,
    complex: bool,
    space: bool,
    /// letters that mean something in this product only, like z in space
    letters: Vec<&'static str>,
    /// what is missing in the table of names, and what isn't as it should be but can be told
    pub problems: Vec<String>,
    pub remarks: Vec<String>,
    /// {address: (file, its data in base64)}
    pub pictures: IndexMap<String, (String, String)>,
    count: HashMap<String, usize>,
    pub memory: Memory,
    /// {id: its formula}
    body: HashMap<Str, Body>,
    /// {name: the id of what defines it}, its value and its parameters
    defined: IndexMap<Str, Str>,
    trees: IndexMap<Str, Tree>,
    params: HashMap<Str, Option<Vec<Str>>>,
    actions: Names,
    kinds: Kinds,
    /// what actions write to
    assigned: Names,
    /// {name in the graph: name in the source}
    new: IndexMap<Str, Str>,
    /// functions of Desmos this graph calls whose names a program may take for itself
    calls: Names,
    /// the pictures and shapes of the table that were found
    seen: HashSet<Str>,
}

fn blank(kind: Kind) -> Decl {
    Decl::new(kind, &"".into(), 0)
}

fn sets_in(x: &Tree) -> Names {
    let mut out = Names::new();
    each(x, |y| if let Node::Set(n, _) = &**y { _ = out.insert(n.clone()) });
    out
}

fn latex(text: &str) -> Tree {
    Tree::new(Node::Latex(vec![Piece::Text(text.into())]))
}

/// a tree without what stands in the sums over n
fn without_sums(x: &Tree, n: &Str) -> Tree {
    if let Some((m, inside)) = sum_of(x)
        && m == n
        && let Node::For(_, binds) = &**inside
    {
        return without_sums(&binds[0].1, n);
    }
    tree::over(x, &mut |y| without_sums(y, n))
}

/// small letters and digits with - between them, for a file
fn slug(title: &str) -> String {
    let title = title.to_lowercase();
    title.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-")
}

fn text(e: &Object, key: &str) -> String {
    text_of(e, key).into()
}

/// what names.txt knows a picture or shape by: its formulas, not ids or picture addresses, which move between builds
/// (nor the numbers in names like Y_{t12}, which a tool hands out)
fn stamp(e: &Object) -> String {
    let of = |o: Option<&Value>, key: &str| o.and_then(|o| o.get(key)).cloned().unwrap_or(Value::Null);
    let mut formulas: Vec<Value> = ["latex"].into_iter().chain(FORMULAS).map(|key| e.get(key).cloned().unwrap_or(Value::Null)).collect();
    formulas.push(of(e.get("clickableInfo"), "latex"));
    let said = dump_ascii(&formulas.into());
    let (mut out, mut rest) = (String::new(), &said[..]);
    while let Some(at) = rest.find("_{") {
        let digits = rest[at + 2..].strip_prefix(|c: char| c.is_ascii_lowercase()).map(|s| (s, s.trim_start_matches(|c: char| c.is_ascii_digit())));
        let is_name = rest[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        match digits.filter(|(s, after)| is_name && after.len() < s.len() && after.starts_with('}')) {
            Some((s, after)) => {
                out += &rest[..rest.len() - s.len()];
                rest = after;
            }
            None => {
                out += &rest[..at + 2];
                rest = &rest[at + 2..];
            }
        }
    }
    sha1_hex(&(out + rest))[..8].into()
}

impl<'a> Taker<'a> {
    pub fn new(project: &'a Project<'a>, state: Object, known: HashMap<Str, Str>) -> Result<Self> {
        Taker::with_plain(project, state, known, HashSet::new())
    }

    fn with_plain(project: &'a Project<'a>, state: Object, known: HashMap<Str, Str>, mut plain: HashSet<Str>) -> Result<Self> {
        plain.extend(items(&state).iter().filter_map(Value::as_object).filter(|e| is_row(e) && is_odd(e)).map(|e| Str::from(text_of(e, "id"))));
        let table = project.text("names.txt").map(|text| NameTable::read(&text, &project.place("names.txt"))).transpose()?;
        let defined: Names = items(&state).iter().filter_map(Value::as_object).filter_map(|e| split_define(text_of(e, "latex")).name).collect();
        let mut out = Taker {
            project,
            table,
            known,
            plain,
            fns: functions(&state, None),
            complex: is_complex(&state),
            space: product(&state) == Some(Product::Space),
            letters: letters(&state, |n| defined.contains(n)),
            state,
            problems: vec![],
            remarks: vec![],
            pictures: IndexMap::new(),
            count: HashMap::new(),
            memory: Memory::default(),
            body: HashMap::new(),
            defined: IndexMap::new(),
            trees: IndexMap::new(),
            params: HashMap::new(),
            actions: Names::new(),
            kinds: Kinds::default(),
            assigned: Names::new(),
            new: IndexMap::new(),
            calls: Names::new(),
            seen: HashSet::new(),
        };
        let items: Vec<Object> = out.items();
        out.read_definitions(&items);
        out.find_actions(&items);
        out.calls = out.asked(&items);
        out.give_names();
        Ok(out)
    }

    /// does a name mean something to Desmos by itself in this graph?
    fn is_free(&self, n: &str) -> bool {
        is_free(n) || self.complex && n == "i" || self.letters.contains(&n)
    }

    pub fn items(&self) -> Vec<Object> {
        items(&self.state).iter().filter_map(Value::as_object).cloned().collect()
    }

    fn missing(&mut self, message: String) {
        if self.table.is_some() { self.problems.push(message) } else { self.remarks.push(message) }
    }

    // ---- what defines what
    fn read_definitions(&mut self, items: &[Object]) {
        for e in items {
            let id: Str = text_of(e, "id").into();
            let formula = text_of(e, "latex");
            if text_of(e, "type") == "expression" && !formula.trim_matches(['\\', ' ']).is_empty() {
                let d = split_define(formula);
                let (mut n, mut params) = (d.name, d.params);
                let mut tree = None;
                if self.space && n.as_ref().is_some_and(|n| ONLY_THERE.contains(&&**n)) {
                    self.body.insert(id, (None, None, read(formula, &self.fns))); // z = x * y: a surface
                    continue;
                }
                if n.as_ref().is_some_and(|n| self.is_free(n) && !self.fns.contains(n)) {
                    (n, params) = (None, None); // i=3 among complex numbers, r(t)=t beside r=2: they define nothing
                    tree = Some(latex(formula));
                }
                if let Some(first) = n.as_ref().and_then(|n| self.defined.get(n)) {
                    let twice = n.take().unwrap_or_else(|| "".into());
                    self.remarks.push(format!("{twice} is defined twice (id {first} and {id}): the second one is kept as a shape"));
                    params = None;
                    tree = Some(latex(formula));
                }
                let mut tree = tree.unwrap_or_else(|| read(&d.body, &self.fns));
                if n.is_some() && matches!(*tree, Node::Compare(..)) {
                    tree = raw(&d.body); // a = 4y = 2: nothing Desmos understands either
                }
                let plain = self.plain.contains(&id);
                if plain {
                    tree = Tree::new(Node::List(vec![]));
                }
                if let Some(n) = &n {
                    self.defined.insert(n.clone(), id.clone());
                    self.trees.insert(n.clone(), tree.clone());
                    self.params.insert(n.clone(), params.clone());
                }
                if plain {
                    continue;
                }
                self.body.insert(id.clone(), (n, params, tree));
            }
            for c in e.get("columns").and_then(Value::as_array).into_iter().flatten() {
                let formula = c.get("latex").and_then(Value::as_str).unwrap_or("");
                if let Some(n) = split_define(&format!("{formula}=")).name.filter(|n| !self.defined.contains_key(n)) {
                    self.defined.insert(n.clone(), id.clone());
                    self.trees.insert(n, Tree::new(Node::List(vec![])));
                }
            }
        }
        while let Some(n) = self.hopeless() {
            // a = a + 1, which Desmos marks as wrong: kept as it is
            let id = self.defined[&n].clone();
            let formula = items.iter().find(|e| text_of(e, "id") == &*id).map_or("", |e| text_of(e, "latex"));
            let tree = latex(&split_define(formula).body);
            self.trees.insert(n, tree.clone());
            if let Some(body) = self.body.get_mut(&id) {
                body.2 = tree;
            }
        }
    }

    /// the first of some definitions that need each other and never come to an end
    fn hopeless(&self) -> Option<Str> {
        let params = |n: &Str| self.params.get(n).and_then(Option::as_ref);
        let values: IndexMap<&Str, &Tree> = self.trees.iter().filter(|(_, x)| !any(x, |y| matches!(**y, Node::Set(..)))).collect();
        let reads_of = |n: &Str, x: &Tree| -> BTreeSet<Str> {
            names_in(x).into_iter().filter(|m| values.contains_key(m) && !params(n).is_some_and(|own| own.contains(m))).collect()
        };
        let reads = values.iter().map(|(n, x)| ((*n).clone(), reads_of(n, x))).collect();
        let is_hopeless = |ring: &Vec<Str>| {
            let names: Names = ring.iter().cloned().collect();
            let has_end = |n: &Str| late(&self.trees[n], &names).is_ok_and(|x| !endless(&x, &names));
            ring.iter().any(|n| params(n).is_none()) || !ring.iter().any(has_end)
        };
        rings(&reads).into_iter().find(is_hopeless).map(|ring| ring[0].clone())
    }

    fn find_actions(&mut self, items: &[Object]) {
        loop {
            let more: Vec<Str> = self.trees.iter().filter(|(n, x)| !self.actions.contains(*n) && is_action(x, &self.actions)).map(|(n, _)| n.clone()).collect();
            if more.is_empty() {
                break;
            }
            self.actions.extend(more);
        }
        let params = self.params.iter().map(|(n, own)| (n.clone(), own.clone().unwrap_or_default())).collect();
        self.kinds = Kinds::new(self.trees.iter().map(|(n, x)| (n.clone(), x.clone())).collect(), params, self.space);
        for e in items {
            let own = self.body.get(text_of(e, "id"));
            for (spot, s) in crate::graphs::formulas_of(e) {
                match own.filter(|_| spot.is_main()) {
                    Some((_, _, x)) => self.assigned.extend(sets_in(x)),
                    None => self.assigned.extend(sets_in(&read(&s, &self.fns))),
                }
            }
        }
    }

    /// the functions for `calls`
    fn asked(&mut self, items: &[Object]) -> Names {
        let mut out = Names::new();
        let mut look = |x: &Tree| each(x, |y| if let Node::Builtin(f, ..) = &**y && yields(f) { _ = out.insert(f.clone()) });
        for e in items {
            let own = self.body.get(text_of(e, "id"));
            for (spot, s) in crate::graphs::formulas_of(e) {
                match own.filter(|_| spot.is_main()) {
                    Some((_, _, x)) => look(x),
                    None => look(&read(&s, &self.fns)),
                }
            }
        }
        ticker_spots(&mut self.state, &mut |s| look(&read(s, &self.fns)));
        out
    }

    // ---- names
    fn give_names(&mut self) {
        let mut taken: Names = self.known.values().cloned().collect();
        for n in self.defined.keys() {
            let given = self.table.as_ref().and_then(|table| table.new.get(n)).or_else(|| self.known.get(n));
            if let Some(s) = given {
                taken.insert(s.clone());
                self.new.insert(n.clone(), s.clone());
                continue;
            }
            if self.table.is_some() {
                self.problems.push(format!("no name for {n}"));
            }
            let action = n.strip_prefix("A_{").filter(|_| self.actions.contains(n)).and_then(|s| s.chars().next().map(|c| (c, &s[c.len_utf8()..])));
            let mut name = match action {
                _ if n.starts_with(OBJECT) => self.object_name(n, &taken),
                Some((first, rest)) if first.is_ascii_alphabetic() => format!("{}{}", first.to_ascii_lowercase(), rest.strip_suffix('}').unwrap_or(rest)),
                _ => guess(n),
            };
            if is_reserved(&name) || is_fragile(&name) || self.calls.contains(&*name) || self.complex && name == "i" {
                name += "Value";
            }
            let (base, mut k) = (name.clone(), 2);
            while taken.contains(&*name) {
                name = format!("{base}{k}");
                k += 1;
            }
            taken.insert(name.as_str().into());
            self.new.insert(n.clone(), name.into());
        }
        let mut graph_names: HashMap<Str, &Str> = HashMap::new();
        for (n, s) in &self.new {
            if is_reserved(s) {
                self.problems.push(format!("{n}: '{s}' is a word of the language"));
            }
            if is_fragile(s) || self.calls.contains(s) {
                // its calls and the hidden function's couldn't be told apart
                self.problems.push(format!("{n}: '{s}' is a hidden function of Desmos, choose another name"));
            }
            if self.project.set.source_names {
                let d = desmos(s);
                if let Some(other) = graph_names.get(&d) {
                    self.problems.push(format!("{n} and {other} would both become {d}"));
                }
                graph_names.insert(d, n);
                if s.chars().count() < 3 && !self.actions.contains(n) {
                    self.problems.push(format!("{n}: '{s}' is too short to say anything"));
                }
            }
        }
        self.memory.names = self.new.iter().map(|(n, s)| (s.clone(), n.clone())).collect();
        if let Some(table) = &self.table {
            let gone = table.new.keys().filter(|n| !self.defined.contains_key(*n));
            self.problems.extend(gone.map(|n| format!("names.txt names {n}, which the graph no longer defines")));
        }
    }

    /// a name for an object of a construction: its label if that can be one, else what it is and its number: circle12
    fn object_name(&self, n: &Str, taken: &Names) -> String {
        let id = &self.defined[n];
        let e = items(&self.state).iter().filter_map(Value::as_object).find(|e| text_of(e, "id") == &**id);
        let label = e.filter(|e| is_truthy(e.get("showLabel"))).map_or("", |e| text_of(e, "label"));
        let can_be = !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphabetic());
        if can_be && !(taken.contains(label) || self.is_free(label) || is_reserved(label) || yields(label) || is_fragile(label)) {
            return label.into();
        }
        guess_object(n, &self.what(n))
    }

    /// "point", "circle", "rotate" ...: what an object is
    fn what(&self, n: &Str) -> String {
        let x = called(&self.trees[n]);
        if self.params.get(n).is_some_and(Option::is_some) {
            return if let Node::Builtin(f, ..) = &*x { f.to_string() } else { "move".into() };
        }
        match object_of(&x, &self.kinds.trees, &self.kinds.params, &[]) {
            Some(Makes::Is(what)) => what.into(),
            _ => "object".into(),
        }
    }

    /// the source name of every name of its own in one formula (parameters, for, with), by the table or its letter.
    /// None: this formula can't be told in the source. old: what the graph calls it
    fn names_of(&mut self, key: &Str, x: &Tree, params: &[Str], old: Option<&Str>) -> Option<HashMap<Str, Str>> {
        let mut own: IndexSet<Str> = params.iter().cloned().collect();
        for (word, s) in bound_in(x) {
            let is_defined = self.defined.contains_key(&s);
            if is_defined && (word == Bound::For || word == Bound::Sum && names_in(&without_sums(x, &s)).contains(&s)) {
                return None;
            }
            if (!is_defined || word == Bound::Sum) && !(word == Bound::Curve && is_free(&s)) {
                own.insert(s);
            }
        }
        let mut mine: IndexMap<Str, Str> = self.memory.locals.get(key).into_iter().flatten().map(|(k, v)| (v.clone(), k.clone())).collect();
        let mut used: Names = names_in(x).iter().filter_map(|n| self.new.get(n).cloned()).chain(mine.values().cloned()).collect();
        for s in own {
            if mine.contains_key(&s) {
                continue;
            }
            let want = match &self.table {
                Some(table) => table.of_local(old.unwrap_or(key), &s),
                None => Some(guess_local(&s).into()),
            };
            let want = want.unwrap_or_else(|| {
                self.problems.push(format!("no word for the letter {} ({s} in {key})", s.chars().next().unwrap_or(' ')));
                guess(&s).into()
            });
            let (mut name, mut k) = (want.clone(), 2);
            let is_word = |name: &str| is_reserved(name) && name != "theta" || self.complex && name == "i";
            while used.contains(&name) || is_word(&name) || self.calls.contains(&name) || self.memory.names.contains_key(&name) {
                name = format!("{want}{k}").into();
                k += 1;
            }
            used.insert(name.clone());
            mine.insert(s, name);
        }
        let is_known = |n: &Str| mine.contains_key(n) || self.new.contains_key(n) || self.is_free(n);
        if !matches!(**x, Node::Latex(_))
            && let Some(free) = names_in(x).into_iter().find(|n| !is_known(n))
        {
            self.missing(format!("{key} reads {free}, which nothing defines"));
            return None;
        }
        if !mine.is_empty() {
            self.memory.locals.insert(key.clone(), mine.iter().map(|(k, v)| (v.clone(), k.clone())).collect());
        }
        Some(mine.into_iter().collect())
    }

    /// a formula with the names of the source
    pub fn told(&mut self, key: &Str, x: &Tree, params: &[Str], old: Option<&Str>) -> Tree {
        self.told_as(key, x, params, old, false)
    }

    /// drawn: its comparison is the curve itself
    fn told_as(&mut self, key: &Str, x: &Tree, params: &[Str], old: Option<&Str>, drawn: bool) -> Tree {
        let x = &transposed(x, self.defined.contains_key("T") || params.iter().any(|n| &**n == "T"));
        let is_strange = |y: &Tree| matches!(&**y, Node::Builtin(f, ..) | Node::Dot(_, f, _) if sum_of(y).is_none() && !BUILTINS.contains(&&**f) && !yields(f) && !is_fragile(f));
        let own = if !any(x, is_strange) && sayable(x, drawn) { self.names_of(key, x, params, old) } else { None };
        let (x, own) = match own {
            Some(own) => (x.clone(), own),
            None => {
                let x = raw(&show(x)); // as it stands, then
                let own = self.names_of(key, &x, params, old).unwrap_or_default();
                (x, own)
            }
        };
        let new = |n: &Str| own.get(n).or_else(|| self.new.get(n)).cloned();
        let Node::Latex(pieces) = &*x else { return rename(&x, &mut |n| new(n).unwrap_or_else(|| n.clone())) };
        let mut out: Vec<Piece> = vec![];
        for p in pieces {
            let s = match p {
                Piece::Name(n) => {
                    let Node::Name(n) = &**n else { continue };
                    if let Some(s) = new(n) {
                        out.push(Piece::Name(name(s)));
                        continue;
                    }
                    &Str::from(write_objects(n))
                }
                Piece::Text(s) if s.is_empty() => continue,
                Piece::Text(s) => s,
            };
            match out.last_mut() {
                Some(Piece::Text(before)) => *before = format!("{before}{s}").into(),
                _ => out.push(Piece::Text(s.clone())),
            }
        }
        Tree::new(Node::Latex(out))
    }

    /// the same for an action; one that isn't made of statements stands as it is
    pub fn doing(&mut self, key: &Str, x: &Tree, params: &[Str], old: Option<&Str>) -> Tree {
        if is_block(x) && is_action(x, &self.actions) { self.told(key, x, params, old) } else { self.told(key, &raw(&show(x)), params, old) }
    }

    pub fn read(&self, formula: &str) -> Tree {
        read(formula, &self.fns)
    }

    /// names in notes: J_Owned -> $ownedJokers, J_{Owned} -> $[ownedJokers]
    fn mention(&self, text: &str) -> String {
        let (mut out, mut from) = (String::new(), 0);
        for (at, _) in text.match_indices('_') {
            let Some(letter) = text[from..].get(..at.saturating_sub(from)).and_then(|s| s.chars().next_back()).filter(char::is_ascii_alphabetic) else { continue };
            if text[..at - 1].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '\\') {
                continue;
            }
            let index = &text[at + 1..];
            let inside = index.strip_prefix('{').unwrap_or(index);
            let braces = inside.len() < index.len();
            let size = inside.bytes().take_while(u8::is_ascii_alphanumeric).count();
            if size == 0 || braces && !inside[size..].starts_with('}') {
                continue;
            }
            out += &text[from..at - 1];
            from = at + 1 + size + 2 * usize::from(braces);
            out += &match self.new.get(&*format!("{letter}_{{{}}}", &inside[..size])) {
                Some(s) if braces => format!("$[{s}]"),
                Some(s) => format!("${s}"),
                None => text[at - 1..from].into(),
            };
        }
        out + &text[from..]
    }

    fn unmention(&self, text: &str) -> String {
        in_note(text, &mut |whole, n| {
            let graph = self.memory.names.get(n)?;
            Some(if whole.starts_with("$[") { graph.to_string() } else { graph.replace(['{', '}'], "") })
        })
    }

    fn label(&self, text: &str) -> String {
        labels(text, &mut |n, _| self.new.get(n).map(|s| format!("${{{s}}}")))
    }

    /// json for the source: known names in its formulas as ${name}
    fn hide(&self, mut json: Object) -> Object {
        spots(&mut json, &mut |_, s| {
            let Node::Latex(pieces) = &*raw(s) else { return };
            *s = pieces.iter().map(|p| match p {
                Piece::Text(s) => to_braces(s),
                Piece::Name(n) => {
                    let n = n.own_name().cloned().unwrap_or_else(|| "".into());
                    self.new.get(&n).map_or_else(|| write_objects(&n), |s| format!("${{{s}}}"))
                }
            }).collect();
        });
        json
    }

    fn hidden(&self, key: &str, v: Value) -> Value {
        self.hide(Object::from_iter([(key.to_string(), v)])).shift_remove(key).unwrap_or(Value::Null)
    }

    // ---- items
    fn key_for(&mut self, kind: &str, name: &str) -> Str {
        let key = format!("{kind}:{name}");
        let count = self.count.entry(key.clone()).or_insert(0);
        *count += 1;
        if *count == 1 { key.into() } else { format!("{key}:{count}").into() }
    }

    /// the name of a picture or shape
    fn item_name(&mut self, e: &Object, kind: &str, fallback: &str) -> Str {
        let s = stamp(e);
        if let Some(name) = self.table.as_ref().and_then(|table| table.item.get(&*s)) {
            self.seen.insert(s.into());
            return name.clone();
        }
        let name = self.label(fallback);
        if self.table.is_some() && (self.count.contains_key(&format!("{kind}:{name}")) || matches!(fallback, "shape" | "")) {
            let id = text_of(e, "id");
            let said = if fallback.is_empty() { self.body.get(id).map_or(String::new(), |b| show(&b.2).chars().take(70).collect()) } else { fallback.into() };
            self.problems.push(format!("no name for {kind} #{s} (id {id}, {})", repr(&said)));
        }
        name.into()
    }

    /// None: an item that says nothing
    pub fn declaration(&mut self, e: &Object) -> Option<Taken> {
        let (kind, id) = (text_of(e, "type"), text_of(e, "id"));
        let mut keep = Object::new();
        let mut rest: Object = e.iter().filter(|(k, _)| !matches!(&***k, "type" | "id" | "folderId")).map(|(k, v)| (k.clone(), v.clone())).collect();
        let plain = matches!(kind, "image" | "expression") && self.plain.contains(id);
        if id == CONSTRUCTION && rest.len() == 2 && text_of(&rest, "title") == "geometry" && rest.get("secret") == Some(&Value::Bool(true)) {
            let is_in = |x: &Object| text_of(x, "folderId") == CONSTRUCTION && !text_of(x, "latex").is_empty();
            if !items(&self.state).iter().filter_map(Value::as_object).any(is_in) {
                return None; // every graph of Desmos Geometry has one
            }
            let mut d = blank(Kind::Folder);
            (d.name, d.object) = (Some("geometry".into()), true);
            keep.insert("title".into(), "geometry".into());
            return Some((d, self.key_for("folder", CONSTRUCTION), keep));
        }
        match kind {
            "folder" => {
                let title = rest.shift_remove("title").unwrap_or_else(|| "".into());
                let mut d = blank(Kind::Folder);
                d.name = Some(title.as_str().unwrap_or("").into());
                if !is_truthy(rest.shift_remove("collapsed").as_ref()) {
                    d.fields.insert("open".into(), Field::yes(true));
                    if let Some(v) = e.get("collapsed") {
                        keep.insert("collapsed".into(), v.clone());
                    }
                }
                for k in ["slider", "color", "colorLatex"] {
                    if k != "slider" && rest.get(k).is_some_and(Value::is_string) {
                        continue;
                    }
                    if let Some(v) = rest.shift_remove(k)
                        && let Value::Object(also) = keep.entry("also").or_insert_with(|| json!({}))
                    {
                        also.insert(k.into(), v); // left there by some program: a folder has none
                    }
                }
                if let Some(v) = e.get("folderId").filter(|v| is_truthy(Some(v))) {
                    if let Value::Object(also) = keep.entry("also").or_insert_with(|| json!({})) {
                        also.insert("folderId".into(), v.clone()); // nor is one in another
                    }
                }
                d.fields.extend(self.other(rest, None));
                keep.insert("title".into(), title);
                let key = self.key_for("folder", d.name());
                return Some((d, key, keep));
            }
            "text" => {
                let mut d = blank(Kind::Note);
                d.text = self.mention(text_of(e, "text")).into();
                let is_same = || {
                    let again = syntax::read(&syntax::write(std::slice::from_ref(&d)).ok()?, &"".into()).ok()?;
                    (again.first()?.text == d.text && self.unmention(&d.text) == text_of(e, "text")).then_some(())
                };
                if rest.len() != 1 || !rest.contains_key("text") || is_same().is_none() {
                    return None;
                }
                let key = self.key_for("note", &format!("#{}", &sha1_hex(&d.text)[..12]));
                return Some((d, key, keep));
            }
            "image" if !plain => {}
            "expression" if !plain => if !self.body.contains_key(id) {
                return None;
            },
            _ => {
                let mut d = blank(Kind::Raw);
                d.defines = self.defined.iter().filter(|(_, i)| &***i == id).map(|(n, _)| self.new[n].clone()).collect();
                let title = text(&rest, "title");
                let own = d.defines.first().filter(|_| plain).map(|n| n.to_string());
                let title = if title.is_empty() { own.unwrap_or_else(|| format!("{kind} {id}")) } else { title };
                d.name = Some(self.item_name(e, "raw", &title));
                d.json = self.hide(std::iter::once(("type".to_string(), kind.into())).chain(rest).collect());
                let key = self.key_for("raw", d.name());
                return Some((d, key, keep));
            }
        }
        let (d, key) = if kind == "image" { self.image(e, &mut rest, &mut keep) } else { self.expression(e, &mut rest, &mut keep) };
        Some(self.with_look(d, key, e, rest, keep))
    }

    fn image(&mut self, e: &Object, rest: &mut Object, keep: &mut Object) -> (Decl, Str) {
        let mut d = blank(Kind::Image);
        let label = rest.shift_remove("name").and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        d.name = Some(self.item_name(e, "image", &label));
        let key = self.key_for("image", d.name());
        let url = text(rest, "image_url");
        rest.shift_remove("image_url");
        let web = &self.project.set.web_pictures;
        let there = url.strip_prefix(&**web).filter(|_| !web.is_empty()).map(String::from);
        let address = self.picture_file(&url, &label).or(there).unwrap_or(url);
        d.fields.insert("picture".into(), Field::Text(address.into()));
        let inert = rest.shift_remove("disableGraphInteractions").unwrap_or(Value::Null);
        let usual = if e.contains_key("clickableInfo") { Value::Null } else { Value::Bool(true) };
        if !json::equal(&inert, &usual) {
            d.fields.insert("inert".into(), Field::yes(is_truthy(Some(&inert))));
        }
        keep.insert("name".into(), label.into());
        (d, key)
    }

    /// a picture inside the graph becomes a file: its address in the source. None: it stays as it is
    fn picture_file(&mut self, url: &str, label: &str) -> Option<String> {
        if let Some((file, _)) = self.pictures.get(url) {
            return Some(format!("pictures/{file}"));
        }
        let (kind, data) = picture_in(url)?;
        if from_base64(data).map(|raw| base64(&raw)).as_deref() != Some(data) {
            return None;
        }
        let end = match kind {
            "jpeg" => "jpg",
            "svg+xml" => "svg",
            kind => kind,
        };
        let base = Some(slug(&crate::texts::in_braces(label, false, &mut |n| Some(n.into())))).filter(|s| !s.is_empty()).unwrap_or_else(|| "picture".into());
        let (mut file, mut k) = (format!("{base}.{end}"), 2);
        while self.pictures.values().any(|(taken, _)| *taken == file) {
            file = format!("{base}-{k}.{end}");
            k += 1;
        }
        self.pictures.insert(url.into(), (file.clone(), data.into()));
        Some(format!("pictures/{file}"))
    }

    fn expression(&mut self, e: &Object, rest: &mut Object, keep: &mut Object) -> (Decl, Str) {
        let id = text_of(e, "id");
        let (n, params, x) = self.body[id].clone();
        rest.shift_remove("latex");
        let hidden = is_truthy(rest.shift_remove("hidden").as_ref());
        let does = is_action(&x, &self.actions);
        let Some(n) = n else {
            let title = self.item_name(e, if does { "action" } else { "drawing" }, "");
            let mut d = blank(if does { Kind::Action } else { Kind::Draw });
            let until: Str = format!("id {id}").into(); // what it is known by until its formula is told
            let body = if does { self.doing(&until, &x, &[], None) } else { self.told_as(&until, &x, &[], None, true) };
            d.nameless = does;
            d.name = Some(title).filter(|title| !title.is_empty()).or_else(|| does.then(|| format!("nameless {id}").into()));
            let known_by = d.name.as_ref().map_or_else(|| format!("#{}", &sha1_hex(&tree::repr(&body))[..12]), |name| name.to_string());
            d.body = Some(body);
            let key = self.key_for(d.kind.word(), &known_by);
            if let Some(own) = self.memory.locals.shift_remove(&until) {
                self.memory.locals.insert(key.clone(), own);
            }
            d.surface = self.space
                && !does
                && matches!(d.body.as_deref(), Some(Node::Compare(left, rest)) if matches!(&**left, Node::Name(n) if SURFACE.contains(&&**n)) && rest.first().is_some_and(|(sign, _)| *sign == tree::Sign::Equal));
            if does && hidden {
                keep.insert("hidden".into(), true.into());
            }
            if !does && hidden {
                d.fields.insert("hidden".into(), Field::yes(true));
            }
            self.with_slider(&mut d, &key, rest, keep);
            return (d, key);
        };
        let key = self.new[&n].clone();
        let mut d = blank(if does { Kind::Action } else { Kind::Define });
        d.name = Some(key.clone());
        if !does && (self.assigned.contains(&n) || e.contains_key("slider") && is_constant(&x)) {
            d.var = Var::Yes;
        }
        if params.is_some() {
            self.memory.locals.shift_remove(&key);
        }
        let own = params.as_deref().unwrap_or(&[]);
        d.body = Some(if does { self.doing(&key, &x, own, Some(&n)) } else { self.told(&key, &x, own, Some(&n)) });
        if params.is_some() {
            let names: HashMap<&Str, &Str> = self.memory.locals.get(&key).into_iter().flatten().map(|(k, v)| (v, k)).collect();
            d.params = Some(own.iter().map(|p| names.get(p).map_or_else(|| p.clone(), |s| (*s).clone())).collect());
        }
        let labelled = is_truthy(e.get("showLabel")) && is_truthy(e.get("label")) && !does;
        d.shown = labelled || !hidden && !does && self.kinds.draws(&x, params.as_deref(), self.complex);
        if text_of(e, "folderId") == CONSTRUCTION {
            // there everything is seen, and has the color of its kind
            (d.object, d.shown) = (true, labelled || !hidden && params.is_none());
            if !rest.contains_key("colorLatex") && rest.get("color").is_some_and(|c| c == tint(&n, &self.kinds.trees, &self.kinds.params)) {
                rest.shift_remove("color");
            }
        }
        if d.shown && hidden {
            d.fields.insert("hidden".into(), Field::yes(true)); // only its label is seen
        }
        if !d.shown && !hidden {
            keep.insert("hidden".into(), false.into());
        } else if !d.shown && !does && params.is_some() && self.kinds.draws(&x, params.as_deref(), self.complex) {
            d.fields.insert("hidden".into(), Field::yes(true)); // said of a function that would be a curve
        }
        self.with_slider(&mut d, &key, rest, keep);
        (d, key)
    }

    fn with_slider(&mut self, d: &mut Decl, key: &Str, rest: &mut Object, keep: &mut Object) {
        let Some(slider) = rest.shift_remove("slider") else { return };
        if d.is(Kind::Action) {
            keep.insert("slider".into(), slider); // left there by what the row was before
            return;
        }
        let s = slider.as_object().cloned().unwrap_or_default();
        let is_hard = |end: &str, hard: &str| s.get(hard) == Some(&Value::Bool(true)) && is_truthy(s.get(end));
        let infinity = || word("infinity");
        let mut told = |end: &str| {
            let x = self.read(text_of(&s, end));
            self.told(key, &x, &[], None)
        };
        let (low, high, step) = (is_hard("min", "hardMin"), is_hard("max", "hardMax"), is_truthy(s.get("step")));
        d.slider = vec![if low { told("min") } else { Tree::new(Node::Neg(infinity())) }, if high { told("max") } else { infinity() }];
        d.slider.extend(step.then(|| told("step")));
        let is_told = |k: &str| match k {
            "min" | "hardMin" => low,
            "max" | "hardMax" => high,
            "step" => step,
            _ => false,
        };
        let says_nothing = s.is_empty();
        let more: Object = s.into_iter().filter(|(k, _)| !is_told(k)).collect();
        // an end the slider doesn't keep to means nothing
        let is_idle = |k: &str, v: &Value| matches!(k, "min" | "max") || matches!(k, "hardMin" | "hardMax" | "isPlaying" | "step") && !is_truthy(Some(v));
        let (idle, mut more): (Object, Object) = more.into_iter().partition(|(k, v)| is_idle(k, v));
        let mut is_said = says_nothing || !idle.is_empty();
        if !idle.is_empty() {
            keep.insert("slider".into(), idle.into());
        }
        for (word, field) in MOVES {
            let Some(v) = more.get(field) else { continue };
            let told = match (field, v) {
                ("isPlaying", Value::Bool(true)) => Field::yes(true),
                ("playDirection", v) if v.as_f64() == Some(-1.0) => Field::yes(true),
                ("loopMode", Value::String(mode)) => Field::Text(mode.as_str().into()),
                ("animationPeriod", Value::Number(n)) => match n.as_f64().filter(|n| (1.0..1e15).contains(n)) {
                    Some(n) => Field::Tree(num(&n.to_string())),
                    None => continue,
                },
                _ => continue,
            };
            more.shift_remove(field);
            d.fields.insert(word.into(), told);
            is_said = true;
        }
        if is_said && !low && !high && !step {
            d.slider.clear();
        }
        if !more.is_empty() {
            d.fields.insert("sliderOptions".into(), Field::Json(self.hidden("slider", more.into())));
        }
    }

    /// colours, clicks, labels and the like; what has no effect only memory.json keeps
    fn with_look(&mut self, mut d: Decl, key: Str, e: &Object, mut rest: Object, mut keep: Object) -> Taken {
        fn also(keep: &mut Object) -> &mut Object {
            let v = keep.entry("also").or_insert_with(|| Value::Object(Object::new()));
            if !v.is_object() {
                *v = Value::Object(Object::new());
            }
            v.as_object_mut().unwrap_or_else(|| unreachable!("it is an object"))
        }
        let does = d.is(Kind::Action);
        if !d.is(Kind::Image) {
            let is_seen = d.shown || !d.is_named();
            if does || rest.contains_key("color") && rest.contains_key("colorLatex") {
                let color = rest.shift_remove("color");
                also(&mut keep).extend(color.map(|v| ("color".to_string(), v)));
            }
            if !is_seen && !is_truthy(e.get("showLabel")) && !e.contains_key("clickableInfo") {
                // nothing of it is seen
                let looks: Vec<String> = rest.keys().filter(|k| !FORMULAS.contains(&&***k)).cloned().collect();
                for k in looks {
                    let v = rest.shift_remove(&k);
                    also(&mut keep).extend(v.map(|v| (k, v)));
                }
            }
        }
        let click = rest.shift_remove("clickableInfo");
        d.fields.extend(self.other(rest.clone(), Some(&key)));
        if let Some(Value::Object(click)) = click.filter(|click| is_truthy(Some(click))) {
            let action = text_of(&click, "latex");
            let has_action = !action.is_empty();
            if has_action {
                let x = self.read(action);
                let x = self.doing(&key, &x, &[], None);
                d.fields.insert("click".into(), Field::Tree(x));
            }
            let is_usual = |k: &str, v: &Value| k == "latex" || k == "enabled" && json::equal(v, &Value::Bool(true));
            let mut more: Object = click.iter().filter(|(k, v)| !is_usual(k, v)).map(|(k, v)| (k.clone(), v.clone())).collect();
            if !click.contains_key("enabled") {
                more.insert("enabled".into(), Value::Null);
            }
            if !has_action {
                more.insert("latex".into(), click.get("latex").cloned().unwrap_or(Value::Null));
            }
            if let Some(Value::String(says)) = more.get("description") {
                d.fields.insert("clickDescription".into(), Field::Text(says.as_str().into()));
                more.shift_remove("description");
            }
            if !more.is_empty() {
                d.fields.insert("clickOptions".into(), Field::Json(self.hidden("clickableInfo", more.into())));
            }
        }
        if does && !d.fields.is_empty() {
            // an action with colours, clicks ...: they have no effect
            also(&mut keep).extend(e.iter().filter(|(k, _)| rest.contains_key(*k) || *k == "clickableInfo").map(|(k, v)| (k.clone(), v.clone())));
            d.fields = Fields::new();
        }
        if d.fields.contains_key("label") {
            match d.fields.get("showLabel") {
                Some(shown) => if shown.is_yes() {
                    d.fields.shift_remove("showLabel"); // what a label means
                },
                None => {
                    also(&mut keep).insert("label".into(), e["label"].clone());
                    d.fields.shift_remove("label");
                }
            }
        }
        (d, key, keep)
    }

    /// the fields of an item beyond the usual ones. key: what has formulas of its own
    fn other(&mut self, rest: Object, key: Option<&Str>) -> Fields {
        let mut out = Fields::new();
        let (formulas, others): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(k, _)| FORMULAS.contains(&&**k));
        for k in FORMULAS {
            let Some((_, v)) = formulas.iter().find(|(own, _)| own == k) else { continue };
            let field = match (v, key) {
                (Value::String(s), Some(key)) => {
                    let x = self.read(s);
                    Field::Tree(self.told(key, &x, &[], None))
                }
                _ => Field::Json(self.hidden(k, v.clone())),
            };
            out.insert(option_of(k).into(), field);
        }
        for (k, v) in others {
            let color = |v: &str| COLORS.iter().find(|(w, code)| *code == v && !self.memory.names.contains_key(*w)).map(|(w, _)| *w);
            match v {
                Value::Object(ends) if key.is_some() && RANGES.contains(&&*k) && ends.len() == 2 && ["min", "max"].iter().all(|end| !text_of(&ends, end).is_empty()) => {
                    let told = ["min", "max"].map(|end| {
                        let x = self.read(text_of(&ends, end));
                        key.map_or_else(|| x.clone(), |key| self.told(key, &x, &[], None))
                    });
                    out.insert(k.into(), Field::Tree(Tree::new(Node::List(told.into()))));
                }
                Value::String(s) if k == "label" => _ = out.insert("label".into(), Field::Text(self.label(&s).into())),
                Value::String(s) => {
                    let field = color(&s).filter(|_| k == "color").map_or_else(|| Field::Text(s.as_str().into()), |w| Field::Tree(name(w)));
                    out.insert(k.into(), field);
                }
                v => _ = out.insert(option_of(&k).into(), Field::Json(self.hidden(&k, v))),
            }
        }
        out
    }

    /// what the ticker does, if there is one that does something
    pub fn ticker(&mut self) -> Option<Decl> {
        let ticker = self.state.get("expressions")?.get("ticker")?.as_object()?.clone();
        let handler = Some(text_of(&ticker, "handlerLatex")).filter(|s| !s.is_empty() && !self.plain.contains("ticker"))?;
        let mut d = blank(Kind::Every);
        let key = Str::from("ticker");
        let step = self.read(Some(text_of(&ticker, "minStepLatex")).filter(|s| !s.is_empty()).unwrap_or("0"));
        let step = self.told(&key, &step, &[], None);
        if step != num("0") {
            d.fields.insert("minStep".into(), Field::Tree(step));
        }
        let x = self.read(handler);
        d.body = Some(self.doing(&key, &x, &[], None));
        Some(d)
    }

    // ---- the whole
    /// the files of the source. rows: the names of the rows of its tables, in the source that was there (a graph can't hold them)
    pub fn take(&mut self, rows: &HashMap<Str, Vec<Str>>) -> Result<IndexMap<String, String>> {
        let items = self.items();
        let (mut decls, mut places): (Vec<Decl>, Vec<(&Object, Str)>) = (vec![], vec![]); // places: the item of each
        for e in &items {
            let Some((d, key, mut keep)) = self.declaration(e) else {
                self.memory.items.push(Object::from_iter([("raw".to_string(), e.clone().into())]));
                continue;
            };
            let mut known = Object::from_iter([("key".to_string(), (&*key).into()), ("id".to_string(), e["id"].clone())]);
            known.extend(e.get("folderId").filter(|v| is_truthy(Some(v))).map(|v| ("in".to_string(), v.clone())));
            known.insert("order".into(), e.keys().map(|k| &**k).collect::<Vec<_>>().join(",").into());
            if e.get("hidden") == Some(&Value::Bool(false)) && text_of(e, "type") == "expression" && !d.is(Kind::Raw) {
                // says nothing, but some programs write it
                if let Value::Object(also) = keep.entry("also").or_insert_with(|| json!({})) {
                    also.entry("hidden").or_insert(false.into());
                }
            }
            known.extend(keep);
            if d.is(Kind::Folder) {
                known.extend(e.iter().filter(|(k, _)| !matches!(&***k, "type" | "id")).map(|(k, v)| (k.clone(), v.clone())));
            }
            self.memory.items.push(known);
            decls.push(d);
            places.push((e, key));
        }
        if let Some(table) = &self.table {
            let gone = table.item.iter().filter(|(s, _)| !self.seen.contains(*s));
            self.problems.extend(gone.map(|(s, n)| format!("names.txt names #{s} {}, which the graph no longer has", repr(n))));
        }
        let ticker = self.ticker();
        let mut rest: Object = self.state.iter().map(|(k, v)| (k.clone(), if k == "expressions" { Value::Null } else { v.clone() })).collect();
        if let Some(Value::Object(t)) = self.state.get("expressions").and_then(|x| x.get("ticker")) {
            let is_told = |k: &str| ticker.is_some() && matches!(k, "handlerLatex" | "minStepLatex");
            rest.insert("ticker".into(), t.iter().filter(|(k, _)| !is_told(k)).map(|(k, v)| (k.clone(), v.clone())).collect::<Object>().into());
        }
        let mut files = self.files(decls, &places, ticker, rows)?;
        files.insert(settings::FILE.into(), settings::write(&settings::take(&mut rest)));
        files.insert("graph.json".into(), dump_indented(&rest.into(), 1) + "\n");
        Ok(files)
    }

    fn files(&mut self, mut decls: Vec<Decl>, places: &[(&Object, Str)], ticker: Option<Decl>, rows: &HashMap<Str, Vec<Str>>) -> Result<IndexMap<String, String>> {
        let many = decls.len();
        let slots = if self.table.is_some() { self.files_by_table(&mut decls, places) } else { files_by_folder(places) };
        let has_ticker = ticker.is_some();
        decls.extend(ticker);
        let mut files = self.shorter(slots, &mut decls, rows)?;
        let ticker = if has_ticker { decls.pop() } else { None };
        let written = |ds: &[Decl]| write(ds).map_err(Refused);
        if self.table.is_none() && many <= SMALL {
            let all: Vec<Decl> = std::mem::take(&mut files).into_values().flatten().chain(ticker).collect();
            return Ok(IndexMap::from([("main.plot".to_string(), written(&all)?)]));
        }
        let mut out: IndexMap<String, String> = files.iter().map(|(f, ds)| Ok((f.clone(), written(ds)?))).collect::<Result<_>>()?;
        let include = |f: &String| Decl { name: Some(f.as_str().into()), ..blank(Kind::Include) };
        let main: Vec<Decl> = files.keys().map(include).chain(ticker).collect();
        out.insert("main.plot".into(), written(&main)?);
        Ok(out)
    }

    /// the declarations of each file with groups, blocks and the short forms of formulas. The ticker is the last declaration, if there is one
    fn shorter(&mut self, mut files: IndexMap<String, Vec<Slot>>, decls: &mut [Decl], rows: &HashMap<Str, Vec<Str>>) -> Result<IndexMap<String, Vec<Decl>>> {
        let actions: Actions = actions_of(decls.iter());
        let named = decls.iter().filter(|d| matches!(d.kind, Kind::Define | Kind::Action));
        let taken: Names = named.map(|d| d.name().clone()).collect();
        let writes = |x: &Tree| sets_of(x, &actions).some;
        let mut arranger = Arranger { decls: &mut *decls, taken, writes: &writes };
        let numbers = |items: Vec<Slot>| items.into_iter().filter_map(|slot| if let Slot::One(n) = slot { Some(n) } else { None }).collect();
        for slots in files.values_mut() {
            let has_folders = slots.iter().any(|slot| matches!(slot, Slot::Folder(..)));
            for slot in slots.iter_mut() {
                if let Slot::Folder(_, items) = slot {
                    *items = arranger.arrange(numbers(std::mem::take(items)));
                }
            }
            if !has_folders {
                *slots = arranger.arrange(numbers(std::mem::take(slots)));
            }
        }
        let mut conditions: Vec<Tree> = vec![];
        for slots in files.values_mut() {
            each_slot(slots, &mut |slot| if let Slot::When(c, _) = slot { conditions.push(c.clone()) });
        }
        shorten_all(decls, &mut conditions.iter_mut().collect::<Vec<_>>()).map_err(Refused)?;
        let dot = Dot::new(&mut files, decls);
        let mut conditions = conditions.into_iter();
        for d in decls.iter_mut() {
            let own = d.params().to_vec();
            let fields = d.fields.values_mut().filter_map(|v| if let Field::Tree(x) = v { Some(x) } else { None });
            d.body.iter_mut().chain(fields).for_each(|x| *x = dot.go(x, &own));
        }
        for slots in files.values_mut() {
            each_slot(slots, &mut |slot| match slot {
                Slot::When(c, _) => *c = conditions.next().map_or_else(|| c.clone(), |new| dot.go(&new, &[])),
                Slot::Group(Kind::Table, name, items, own) if let Some(known) = rows.get(name) => {
                    let many = if let [Slot::One(n), ..] = items[..] && let Some(Node::List(xs)) = decls[n].body.as_deref() { xs.len() } else { 0 };
                    if known.len() == many {
                        *own = Some(known.clone());
                    } else {
                        self.problems.push(format!("table {name} has {many} rows, but {} names for them", known.len()));
                    }
                }
                _ => {}
            });
        }
        Ok(files.into_iter().map(|(file, slots)| (file, put_together(slots, decls, &dot, false))).collect())
    }

    /// which file and folder an item goes to: its definition's place in names.txt, or the one its old folder has
    fn files_by_table(&mut self, decls: &mut Vec<Decl>, places: &[(&Object, Str)]) -> IndexMap<String, Vec<Slot>> {
        let table = self.table.clone().unwrap_or_default();
        let is_folder = |e: &Object| text_of(e, "type") == "folder";
        let titles: HashMap<&str, &str> = places.iter().filter(|(e, _)| is_folder(e)).map(|(e, _)| (text_of(e, "id"), text_of(e, "title"))).collect();
        let real: Vec<usize> = (0..places.len()).filter(|&n| !is_folder(places[n].0)).collect();
        let mut folders: IndexMap<Place, Vec<usize>> = table.folders.iter().map(|place| (place.clone(), vec![])).collect();
        let title = |n: usize| titles.get(text_of(places[n].0, "folderId")).copied();
        let old_place = |old: Option<&str>| old.and_then(|old| table.old_folder.get(old).cloned().flatten());
        let mut place: HashMap<usize, Place> = HashMap::new();
        for &n in &real {
            let name = self.body.get(text_of(places[n].0, "id")).and_then(|b| b.0.as_ref());
            let own = name.and_then(|name| table.place.get(name).cloned().flatten()).or_else(|| old_place(title(n)));
            let own = own.unwrap_or_else(|| ("rest.plot".into(), title(n).filter(|old| !old.is_empty()).unwrap_or("Rest").into()));
            folders.entry(own.clone()).or_default();
            place.insert(n, own);
        }
        let mut begun: HashSet<Option<&str>> = HashSet::new();
        for (k, &n) in real.iter().enumerate() {
            // a note goes where the item behind it goes
            let folder = |n: usize| places[n].0.get("folderId");
            if text_of(places[n].0, "type") == "text" {
                let next = real[k + 1..].iter().find(|&&m| folder(m) != folder(n) || text_of(places[m].0, "type") != "text");
                if let Some(next) = next.filter(|&&m| folder(m) == folder(n)) {
                    let begins = if begun.contains(&title(n)) { None } else { old_place(title(n)) };
                    let there = begins.unwrap_or_else(|| place[next].clone());
                    place.insert(n, there);
                }
            }
            begun.insert(title(n));
            folders.entry(place[&n].clone()).or_default().push(n);
        }
        for kind in ["image", "expression"] {
            // What is drawn later is drawn on top. Plain pictures lie under all drawings; one with `foreground` stands in their order
            let is_it = |n: usize| {
                let e = places[n].0;
                let of = text_of(e, "type");
                of == "image" && is_truthy(e.get("foreground")) == (kind == "expression") || kind == of && of == "expression" && (decls[n].is(Kind::Draw) || decls[n].shown)
            };
            let was = real.iter().copied().filter(|&n| is_it(n));
            let now = folders.values().flatten().copied().filter(|&n| is_it(n));
            if let Some((x, y)) = was.zip(now).find(|(x, y)| x != y) {
                self.problems.push(format!("the folders of names.txt change the draw order ({kind}: {} comes before {})", places[y].1, places[x].1));
            }
        }
        let mut files: IndexMap<String, Vec<Slot>> = IndexMap::new();
        for ((file, title), ids) in folders.into_iter().filter(|(_, ids)| !ids.is_empty()) {
            let mut d = blank(Kind::Folder);
            if table.open.contains(&title) {
                d.fields.insert("open".into(), Field::yes(true));
            }
            d.name = Some(title);
            files.entry(file.to_string()).or_default().push(Slot::Folder(decls.len(), ids.into_iter().map(Slot::One).collect()));
            decls.push(d);
        }
        files
    }
}

/// the declarations of the places, each in what it stands in. short: they stand in a group, under their names in there
fn put_together(slots: Vec<Slot>, decls: &[Decl], dot: &Dot, short: bool) -> Vec<Decl> {
    slots.into_iter().map(|slot| match slot {
        Slot::One(n) => {
            let mut d = decls[n].clone();
            if short && d.is(Kind::Define) {
                d.name = d.name.map(|name| dot.short_name(&name).unwrap_or(name));
            }
            d
        }
        Slot::Folder(n, items) => Decl { items: put_together(items, decls, dot, false), ..decls[n].clone() },
        Slot::Group(kind, name, items, rows) => Decl { name: Some(name), items: put_together(items, decls, dot, true), rows, ..blank(kind) },
        Slot::When(cond, items) => Decl { cond: Some(cond), items: put_together(items, decls, dot, false), ..blank(Kind::When) },
    }).collect()
}

/// a file for each folder of the graph
fn files_by_folder(places: &[(&Object, Str)]) -> IndexMap<String, Vec<Slot>> {
    let (mut files, mut file): (IndexMap<String, Vec<Slot>>, String) = (IndexMap::new(), START.into());
    let mut folders: HashMap<&str, String> = HashMap::new();
    for (n, (e, _)) in places.iter().enumerate() {
        let (id, home) = (text_of(e, "id"), text_of(e, "folderId"));
        if text_of(e, "type") == "folder" {
            let title = Some(slug(text_of(e, "title"))).filter(|s| !s.is_empty()).unwrap_or_else(|| "folder".into());
            file = format!("{:02}-{title}.plot", files.len() + 1);
            folders.insert(id, file.clone());
            files.insert(file.clone(), vec![Slot::Folder(n, vec![])]);
            continue;
        }
        // (one that stands apart from its folder, too: memory.json has its place)
        let into = folders.get(home).and_then(|f| files.get_mut(f)).and_then(|slots| slots.iter_mut().find_map(|slot| if let Slot::Folder(_, items) = slot { Some(items) } else { None }));
        match into {
            Some(items) => items.push(Slot::One(n)),
            None => files.entry(file.clone()).or_default().push(Slot::One(n)),
        }
    }
    files
}

/// memory.json, with one entry per line
fn memory_text(memory: &Memory) -> String {
    let rows = |v: &Value| match v {
        Value::Array(xs) => format!("[\n{}\n]", xs.iter().map(dump).collect::<Vec<_>>().join(",\n")),
        Value::Object(o) => format!("{{\n{}\n}}", o.iter().map(|(k, x)| format!("{}: {}", dump(&k.as_str().into()), dump(x))).collect::<Vec<_>>().join(",\n")),
        v => dump(v),
    };
    let parts: Vec<String> = memory.to_json().as_object().into_iter().flatten().map(|(k, v)| format!("{}: {}", dump(&k.as_str().into()), rows(v))).collect();
    format!("{{\n{}\n}}\n", parts.join(",\n"))
}

/// compiles what was written and notes every formula that came out in another spelling
fn learn_spelling(memory: &mut Memory, items: &[Object], state: &Object, project: &Project) -> Result<()> {
    let source = load(project)?;
    let (many, mut every) = (source.decls.len(), source.decls);
    every.extend(source.ticker);
    expand_all(&mut every);
    let mut b = Builder::new(&every[..many], memory.clone(), &source.rest);
    let ticker = every.split_off(many).pop();
    let (made, _) = b.build(project, &mut every, ticker.as_ref(), source.rest)?;
    let made: HashMap<&str, &Object> = crate::graphs::items(&made).iter().filter_map(Value::as_object).map(|e| (text_of(e, "id"), e)).collect();
    let keys: HashMap<Str, Str> = memory.items.iter().filter(|x| x.contains_key("key")).map(|x| (text_of(x, "id").into(), text_of(x, "key").into())).collect();
    for want in items {
        let id = text_of(want, "id");
        let (Some(m), Some(key)) = (made.get(id), keys.get(id)) else { continue };
        let mut spelled: IndexMap<Str, Str> = IndexMap::new();
        let (mine, own) = (crate::graphs::formulas_of(want), crate::graphs::formulas_of(m));
        for (spot, s) in mine.iter().take(own.len()) {
            if own.iter().any(|(other, t)| other == spot && t == s) {
                continue;
            }
            let field = match spot.inside.filter(|_| spot.column.is_none()) {
                Some(inside) => format!("{inside}.{}", spot.key),
                None => spot.key.clone(),
            };
            spelled.insert(field.into(), s.as_str().into());
        }
        if let Some(Value::String(label)) = want.get("label").filter(|label| m.get("label") != Some(label)) {
            spelled.insert("label".into(), label.as_str().into());
        }
        if !spelled.is_empty() {
            memory.spelling.insert(key.clone(), spelled);
        }
    }
    let ticks = state.get("expressions").and_then(|x| x.get("ticker")).and_then(Value::as_object).into_iter().flatten();
    let spelled: IndexMap<Str, Str> = ticks.filter(|(k, _)| matches!(&***k, "handlerLatex" | "minStepLatex")).filter_map(|(k, v)| Some((k.as_str().into(), v.as_str()?.into()))).collect();
    if ticker.is_some() && !spelled.is_empty() {
        memory.spelling.insert("ticker".into(), spelled);
    }
    Ok(())
}

/// What an import made: the files, and what there is to say about it
#[derive(Default)]
pub struct Imported {
    pub files: Texts,
    pub said: Vec<String>,
    /// 1: names are missing and nothing is to be written; 2: the files give another graph
    pub wrong: u8,
}

/// {table: names of its rows} in the source that was there, {its file: text}: a graph can't hold them
pub fn rows_of(sources: &[(String, String)]) -> HashMap<Str, Vec<Str>> {
    let mut out = HashMap::new();
    // a source that can't be read is being replaced
    for decls in sources.iter().filter_map(|(file, text)| syntax::read(text, &file.as_str().into()).ok()) {
        out.extend(all_of(&decls).into_iter().filter_map(|d| Some((d.name.clone()?, d.rows.clone().filter(|rows| !rows.is_empty())?))));
    }
    out
}

/// the ids of the rows and pictures that aren't kept as they are already
fn told_rows(items: &[Object], plain: &HashSet<Str>) -> HashSet<Str> {
    items.iter().filter(|e| is_row(e)).map(|e| Str::from(text_of(e, "id"))).filter(|id| !plain.contains(id)).collect()
}

fn is_row(e: &Object) -> bool {
    matches!(text_of(e, "type"), "expression" | "image")
}

/// the ids of the rows that are why the source of this graph can't be read or built
fn not_told(project: &Project, state: &Object, plain: &HashSet<Str>, files: Option<&Texts>, memory: &Memory, error: &str) -> Result<HashSet<Str>> {
    let mut fresh = Taker::with_plain(project, state.clone(), HashMap::new(), plain.clone())?;
    let items = fresh.items();
    let rows = told_rows(&items, &fresh.plain);
    let mut ids = HashSet::new();
    for e in items.iter().filter(|e| rows.contains(text_of(e, "id"))) {
        let Some((d, _, _)) = fresh.declaration(e) else { continue };
        if write(&[d]).ok().and_then(|text| syntax::read(&text, &"".into()).ok()).is_none() {
            ids.insert(text_of(e, "id").into());
        }
    }
    let Some(files) = files.filter(|_| ids.is_empty()) else { return Ok(ids) };
    let mut again = Project::new(files)?;
    again.set.source_names = project.set.source_names;
    let Ok(source) = load(&again) else { return Ok(ids) };
    let (many, mut every) = (source.decls.len(), source.decls);
    every.extend(source.ticker);
    expand_all(&mut every);
    let run = every.get(many).map(|d| (d.at.file.clone(), d.at.line as usize));
    let mut b = Builder::new(&every[..many], memory.clone(), &source.rest);
    let by_key: HashMap<&str, &str> = memory.items.iter().filter(|x| x.contains_key("key")).map(|x| (text_of(x, "key"), text_of(x, "id"))).collect();
    let keys: Vec<Str> = every[..many].iter().map(|d| b.key(d)).collect();
    for line in error.lines() {
        let mut parts = line.splitn(3, ':');
        let (Some(file), Some(Ok(at)), Some(_)) = (parts.next(), parts.next().map(str::parse::<usize>), parts.next()) else { continue };
        if run.as_ref().is_some_and(|(f, line)| &**f == file && *line <= at) {
            ids.insert("ticker".into());
            continue;
        }
        let there = every[..many].iter().zip(&keys).filter(|(d, _)| &*d.at.file == file && d.at.line as usize <= at).last();
        ids.extend(there.and_then(|(_, key)| by_key.get(&**key)).map(|id| Str::from(*id)).filter(|id| rows.contains(id)));
    }
    Ok(ids)
}

/// one try: what was made, what differs, and what went wrong on the way
struct Try {
    out: Imported,
    memory: Memory,
    different: Vec<String>,
    error: Option<Refused>,
    /// 1: there are names missing, and nothing is to be written
    stop: bool,
}

fn try_over(project: &Project, state: &Object, draft: bool, rows: &HashMap<Str, Vec<Str>>, plain: &HashSet<Str>) -> Result<Try> {
    let mut done = Try { out: Imported::default(), memory: Memory::default(), different: vec![], error: None, stop: false };
    let (files, taker) = roomy(|| {
        let mut taker = Taker::with_plain(project, state.clone(), HashMap::new(), plain.clone())?;
        Ok((taker.take(rows), taker))
    })?;
    let files = match files {
        Ok(files) => files,
        Err(e) => {
            done.error = Some(e);
            return Ok(done);
        }
    };
    let out = &mut done.out;
    out.said = once_only(&taker.remarks).into_iter().map(|r| format!("note: {r}")).collect();
    let problems = once_only(&taker.problems);
    if !problems.is_empty() {
        let end = format!("{} problems{}", problems.len(), if draft { "" } else { ": nothing written" });
        out.said.extend(problems);
        out.said.push(end);
        if !draft {
            out.wrong = 1;
            done.stop = true;
            return Ok(done);
        }
    }
    let many = files.len() - 1;
    out.files.extend(files);
    if project.known {
        out.files.extend(project.text("project.json").map(|text| ("project.json".to_string(), text)));
    } else {
        let settings = dump_indented(&json!({"output": "graph.txt", "graphNames": "kept"}), 2) + "\n";
        out.files.insert("project.json".into(), settings);
    }
    for (file, data) in taker.pictures.values() {
        let name = format!("pictures/{file}");
        let address = data_address(&name, data);
        out.files.insert(name, address);
    }
    let items = taker.items();
    done.memory = taker.memory;
    let memory = &mut done.memory;
    let built = (|| {
        let mut again = Project::new(&out.files)?;
        again.set.source_names = project.set.source_names;
        roomy(|| learn_spelling(memory, &items, &taker.state, &again))?;
        let mut made = compile_with(&again, memory.clone())?;
        Ok(differences(&made.graph(&again, true)?, &without_page(taker.state.clone())))
    })();
    done.different = match built {
        Ok(different) => different,
        Err(e) => {
            done.error = Some(e);
            return Ok(done);
        }
    };
    let end = if done.different.is_empty() { "the same graph".to_string() } else { format!("{} DIFFERENCES", done.different.len()) };
    if !taker.plain.is_empty() {
        out.said.push(format!("note: kept as Desmos has them, since the language can't say them: {} rows", taker.plain.len()));
    }
    out.said.push(format!("{many} source files, {} pictures, {} names, {} items; built again: {end}", taker.pictures.len(), memory.names.len(), memory.items.len()));
    if !done.different.is_empty() {
        out.said.extend(done.different.iter().take(20).cloned());
        out.wrong = 2;
    }
    out.files.insert("memory.json".into(), memory_text(memory));
    Ok(done)
}

/// a graph as a program. project: names.txt, project.json; draft: also when names are missing
pub fn take_over(project: &mut Project, state: Object, draft: bool, rows: &HashMap<Str, Vec<Str>>) -> Result<Imported> {
    if !project.known {
        project.set.source_names = false;
    }
    let project = &*project;
    let all: Vec<Object> = items(&state).iter().filter_map(Value::as_object).cloned().collect();
    let (mut plain, mut first): (HashSet<Str>, Option<Refused>) = (HashSet::new(), None);
    loop {
        // a row that can't be told in the source is kept as Desmos has it
        let done = try_over(project, &state, draft, rows, &plain)?;
        if done.stop {
            return Ok(done.out);
        }
        let ids = match &done.error {
            Some(e) => {
                let files = Some(&done.out.files).filter(|files| !files.is_empty());
                let found = roomy(|| not_told(project, &state, &plain, files, &done.memory, &e.0))?;
                let found: HashSet<Str> = found.into_iter().filter(|id| !plain.contains(id)).collect();
                if found.is_empty() { told_rows(&all, &plain).into_iter().chain(once("ticker".into())).filter(|id| !plain.contains(id)).collect() } else { found }
            }
            None => {
                let left = told_rows(&all, &plain);
                let rows = done.different.iter().filter_map(|d| d.strip_prefix("item ")?.split(' ').next()).map(|id| id.trim_end_matches(':')).filter(|id| left.contains(*id));
                let ticker = done.different.iter().filter(|d| d.starts_with("ticker:")).map(|_| "ticker");
                rows.chain(ticker).filter(|id| !plain.contains(*id)).map(Str::from).collect()
            }
        };
        first = first.or(done.error);
        if ids.is_empty() {
            return match first.filter(|_| done.out.said.is_empty() || !done.out.files.contains_key("memory.json")) {
                Some(e) => Err(e),
                None => Ok(done.out),
            };
        }
        plain.extend(ids);
    }
}

fn once_only(messages: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    messages.iter().filter(|m| seen.insert(*m)).cloned().collect()
}
