//! enum, table, record and `when` blocks (plugin/skills/hotplot/manual/data.md): declarations that stand for several others.
//! `screen.shop` is the name `screenShop`: a group is only another way to write definitions whose names start alike.
use crate::declaration::{Decl, Field, Kind};
use crate::python::close_matches;
use crate::tree::{Names, Node, Str, Tree, builtin, each, grouped, name, num, over, set, when, with_bound};
use Node::*;
use indexmap::IndexMap;
use std::collections::HashMap;

/// sell and spot: sellSpot
pub fn joined(group: &str, part: &str) -> Str {
    let mut letters = part.chars();
    let first: String = letters.next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    format!("{group}{first}{}", letters.as_str()).into()
}

/// `held.price` is heldPrice
pub fn joined_path(path: &str) -> Str {
    let mut parts = path.split('.');
    let first = Str::from(parts.next().unwrap_or(""));
    parts.fold(first, |name, part| joined(&name, part))
}

/// the definitions, drawings ... a declaration stands for; conds: the conditions of the `when` blocks around it, outermost first
pub fn apart(mut d: Decl, conds: &[Tree]) -> Vec<Decl> {
    if d.is(Kind::When) {
        let conds: Vec<Tree> = conds.iter().cloned().chain(d.cond).collect();
        return d.items.into_iter().flat_map(|x| apart(x, &conds)).collect();
    }
    if d.kind.is_group() {
        let group = d.name().clone();
        let (kind, rows) = (d.kind, d.rows);
        return d.items.into_iter().map(|mut x| {
            if x.is(Kind::Define) {
                let own = x.name().clone();
                x.name = Some(joined(&group, &own));
                x.group = Some((kind, group.clone(), own));
                x.rows = rows.clone();
            }
            x
        }).collect();
    }
    if d.is(Kind::Folder) {
        d.items = d.items.into_iter().flat_map(|x| apart(x, &[])).collect();
        return vec![d];
    }
    let mut conds = conds.to_vec();
    if let Some(Field::Tree(show)) = d.fields.shift_remove("show") {
        conds.push(show); // show: money > 3
    }
    if conds.is_empty() {
        return vec![d];
    }
    let under = |x: Tree| conds.iter().rev().fold(x, |x, c| when(c.clone(), x, None));
    if d.is(Kind::Image) {
        let center = d.fields.entry("center".into()).or_insert_with(|| Field::Tree(Tree::new(Group(vec![num("0"), num("0")]))));
        if let Field::Tree(x) = center {
            *x = under(x.clone());
        }
    } else if d.is(Kind::Draw) || d.shown {
        d.body = d.body.map(under);
    }
    vec![d]
}

/// what a declaration index says is wrong with it
pub type Told = Vec<(usize, String)>;

struct Group {
    kind: Kind,
    /// the first definition of it
    at: usize,
    parts: Vec<Str>,
    rows: Option<Vec<Str>>,
}

type Groups = IndexMap<Str, Group>;

/// in place: dotted names, row names, held.add(...) and held.keep(...) -> plain names and `->`
pub fn resolve(decls: &mut [Decl]) -> Told {
    let (mut groups, mut names, mut bad): (Groups, HashMap<Str, usize>, Told) = (Groups::new(), HashMap::new(), vec![]);
    for (at, d) in decls.iter().enumerate() {
        if let Some((kind, name, part)) = &d.group {
            let group = groups.entry(name.clone()).or_insert_with(|| Group { kind: *kind, at, parts: vec![], rows: None });
            group.kind = *kind;
            group.parts.push(part.clone());
            group.rows = d.rows.clone().filter(|rows| !rows.is_empty()).or(group.rows.take());
        }
        if d.is_named() {
            names.entry(d.name().clone()).or_insert(at);
        }
    }
    for (n, group) in &groups {
        if let Some(&other) = names.get(n) {
            bad.push((group.at, format!("the {} {n} has the name of a definition ({})", group.kind.word(), decls[other].at)));
        }
    }
    let names: Names = names.into_keys().collect();
    for (at, d) in decls.iter_mut().enumerate() {
        let own = d.params().to_vec();
        let mut w = Resolve { groups: &groups, names: &names, said: vec![] };
        let fields = d.fields.values_mut().filter_map(|v| if let Field::Tree(x) = v { Some(x) } else { None });
        for x in d.body.iter_mut().chain(fields) {
            *x = w.go(x, &own);
        }
        bad.extend(w.said.into_iter().map(|m| (at, m)));
    }
    bad
}

fn near(name: &str, names: &[Str]) -> String {
    close_matches(name, names, 1, 0.6).first().map_or(String::new(), |near| format!(" (did you mean {near}?)"))
}

struct Resolve<'a> {
    groups: &'a Groups,
    /// what else is defined
    names: &'a Names,
    said: Vec<String>,
}

impl Resolve<'_> {
    fn name(&mut self, group: &str, part: &str) -> Str {
        let g = &self.groups[group];
        if !g.parts.iter().any(|p| **p == *part) {
            self.said.push(format!("the {} {group} has no {part}{}", g.kind.word(), near(part, &g.parts)));
        }
        joined(group, part)
    }

    /// own: the names that mean something else here
    fn go(&mut self, x: &Tree, own: &[Str]) -> Tree {
        let is_group = |n: &Str| self.groups.contains_key(n) && !own.contains(n);
        match &**x {
            Member(a, part) if matches!(&**a, Name(n) if is_group(n)) => {
                let Name(group) = &**a else { return x.clone() };
                name(self.name(group, part))
            }
            Row(table, row) => {
                let rows = self.groups.get(table).and_then(|g| g.rows.as_ref()).filter(|_| !own.contains(table));
                match rows.map(|rows| (rows, rows.iter().position(|r| r == row))) {
                    None => self.said.push(format!("{table} is not a table with names for its rows")),
                    Some((rows, None)) => self.said.push(format!("the table {table} has no row \"{row}\"{}", near(row, rows))),
                    Some((_, Some(n))) => return num(&(n + 1).to_string()),
                }
                num("0")
            }
            Set(path, v) if path.contains('.') => {
                let (group, part) = path.split_once('.').unwrap_or((path, ""));
                if !is_group(&group.into()) {
                    let is_value = self.names.contains(group);
                    self.said.push(if is_value { format!("{group} has no {part}: it is not a record") } else { format!("nothing is called {group}") });
                    return Tree::new(Group(vec![]));
                }
                let n = self.name(group, part);
                set(n, self.go(v, own))
            }
            Add(group, _) | Keep(group, _) if own.contains(group) || self.groups.get(group).is_none_or(|g| g.kind != Kind::Record) => {
                self.said.push(format!("{group} is not a record"));
                Tree::new(Group(vec![]))
            }
            Keep(group, c) => {
                let c = self.go(c, own);
                let at = |list: Str| set(list.clone(), Tree::new(At(name(list), vec![c.clone()])));
                grouped(self.groups[group].parts.iter().map(|p| at(joined(group, p))).collect())
            }
            Add(group, given) => self.add(group, given, own),
            Group(xs) => {
                let mut out = vec![]; // what add and keep write belongs to the statements around them
                for y in xs {
                    let z = self.go(y, own);
                    match &*z {
                        Group(zs) if matches!(**y, Add(..) | Keep(..)) => out.extend(zs.iter().cloned()),
                        _ => out.push(z),
                    }
                }
                Tree::new(Group(out))
            }
            For(a, binds) | With(a, binds) => {
                let a = self.go(a, &with_bound(own, binds));
                let binds = binds.iter().map(|(n, v)| (n.clone(), self.go(v, own))).collect();
                crate::syntax::bind(matches!(**x, For(..)), a, binds)
            }
            _ => over(x, &mut |y| self.go(y, own)),
        }
    }

    fn add(&mut self, group: &Str, given: &[(Str, Tree)], own: &[Str]) -> Tree {
        let mut names: Vec<&Str> = given.iter().map(|(p, _)| p).collect();
        names.sort();
        let twice: Names = names.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0].clone()).collect();
        names.dedup();
        for p in &names {
            self.name(group, p);
            if twice.contains(*p) {
                self.said.push(format!("{group}.add gives {p} twice"));
            }
        }
        let parts = &self.groups[group].parts;
        let missing: Vec<&str> = parts.iter().filter(|p| !names.contains(p)).map(|p| &**p).collect();
        if !missing.is_empty() {
            self.said.push(format!("{group}.add needs a value for every list: {} missing", missing.join(", ")));
        }
        let new: Vec<(Str, Tree)> = given.iter().map(|(p, v)| (p.clone(), self.go(v, own))).collect();
        let longer = |p: &Str| {
            let list = joined(group, p);
            crate::tree::given(&new, p).map(|v| set(list.clone(), builtin("join", vec![name(list), v.clone()])))
        };
        grouped(parts.iter().filter_map(longer).collect())
    }
}

/// the lists that an action makes longer or shorter by itself: `ids -> ids[ids > 3]`, `ids -> join(ids, 5)`
pub fn resized(x: &Tree) -> Names {
    let mut out = Names::new();
    each(x, |y| {
        let Set(n, v) = &**y else { return };
        let is_me = |z: &Tree| matches!(&**z, Name(m) if m == n);
        let changes = match &**v {
            At(a, which) => is_me(a) && matches!(&which[..], [c] if matches!(**c, Compare(..) | And(_) | Or(_) | Not(_) | Differs(..))),
            Builtin(f, xs, _) => &**f == "join" && xs.iter().any(is_me),
            _ => false,
        };
        if changes {
            out.insert(n.clone());
        }
    });
    out
}

/// an action that changes the length of some lists of a record and never writes another one: [(the declaration's number, message)].
/// writes(x): the names an action writes, with the actions it runs
pub fn uneven<'a>(decls: impl Iterator<Item = &'a Decl>, records: &IndexMap<Str, Vec<Str>>, writes: &dyn Fn(&Tree) -> Names) -> Told {
    let mut bad = vec![];
    if records.is_empty() {
        return bad;
    }
    for (at, d) in decls.enumerate() {
        for x in d.doings() {
            let now = resized(x);
            if now.is_empty() {
                continue;
            }
            let written = writes(x);
            for (name, lists) in records {
                let Some(changed) = lists.iter().find(|n| now.contains(*n)) else { continue };
                let left: Vec<&str> = lists.iter().filter(|n| !written.contains(*n)).map(|n| &**n).collect();
                if !left.is_empty() {
                    let does = if left.len() == 1 { "does" } else { "do" };
                    let left = left.join(", ");
                    bad.push((at, format!("{changed} changes its length here, but {left} of the same record {name} {does} not (use {name}.add or {name}.keep)")));
                }
            }
        }
    }
    bad
}
