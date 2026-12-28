//! What every definition of a program is: "point", "numbers", "fcn" ... The words stand in front of the names.
use crate::build::{Compiled, lost, once};
use crate::declaration::{Decl, Kind};
use crate::graphs::{Kinds, Lists, What};
use crate::short::{kinds_of, writes};
use crate::tree::{Node, Str, names_in};
use indexmap::IndexMap;
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Type {
    /// what it is or gives
    pub what: What,
    pub is_list: bool,
    pub params: Option<Vec<Str>>,
}

/// a point, points, a list of points
fn a(word: &str) -> String {
    match word {
        "list" => "a list".into(),
        w if w.ends_with('s') => format!("a list of {w}"),
        w => format!("{} {w}", if w.starts_with('a') { "an" } else { "a" }),
    }
}

/// a list of points is a list, too
fn agree(one: &str, other: &str) -> bool {
    one == other || one == "list" && other.ends_with('s') || other == "list" && one.ends_with('s')
}

fn is_empty_list(d: &Decl) -> bool {
    matches!(d.body.as_deref(), Some(Node::List(xs)) if xs.is_empty())
}

fn plural(what: What, is_list: bool) -> String {
    format!("{}{}", what.word(), if is_list { "s" } else { "" })
}

impl Compiled {
    fn definitions(&self) -> impl Iterator<Item = &Decl> {
        self.decls.iter().filter(|d| d.is_named() && d.body.is_some())
    }

    pub fn types(&self) -> IndexMap<Str, Type> {
        let mut kinds = kinds_of(self.definitions());
        let mut out = IndexMap::new();
        for d in self.definitions() {
            let Some(body) = &d.body else { continue };
            let what = if d.is(Kind::Action) { What::Action } else { kinds.of(d.name()) };
            let own: Lists = d.params().iter().map(|p| (p.clone(), false)).collect();
            out.insert(d.name().clone(), Type { what, is_list: what != What::Action && kinds.many(body, &own), params: d.params.clone() });
        }
        out
    }

    /// the word for what a declaration is, for each one
    pub fn type_words(&self) -> Vec<(&Decl, Option<String>)> {
        let types = self.types();
        let mut kinds = Kinds::new(self.definitions().filter_map(|d| Some((d.name().clone(), d.body.clone()?))).collect(), HashMap::new());
        let mut word = |d: &Decl| {
            let t = types.get(d.name()).filter(|_| d.is_named())?;
            if t.what == What::Action {
                return Some("action".into());
            }
            let unsure = t.params.is_none() && d.body.as_ref().is_some_and(|x| kinds.unsure(x));
            match t.what {
                _ if unsure => None,
                What::Equation => None,
                _ if t.params.is_some() => Some("fcn".into()),
                _ if is_empty_list(d) => Some("list".into()),
                what => Some(plural(what, t.is_list)),
            }
        };
        self.decls.iter().map(|d| (d, word(d))).collect()
    }

    /// {line: the word for what is defined there}, for one file. A line of a part that gives different things in its uses has none
    pub fn words_by_line(&self, file: &str) -> BTreeMap<usize, String> {
        let mut found: HashMap<usize, HashSet<String>> = HashMap::new();
        let plays = |d: &Decl| d.is(Kind::Action) && self.parts.sequences.iter().any(|s| s.name() == d.name());
        for (d, word) in self.type_words().into_iter().filter(|(d, _)| *d.at.file == *file && !d.made && !plays(d)) {
            if let Some(word) = word {
                found.entry(d.at.line).or_default().insert(word);
            }
        }
        let only = found.into_iter().filter(|(_, words)| words.len() == 1).flat_map(|(line, words)| words.into_iter().map(move |word| (line, word)));
        let parts = self.parts.named.iter().filter(|d| *d.at.file == *file).map(|d| (d.at.line, "part".to_string()));
        only.chain(parts).collect()
    }

    /// the declarations without a type in front of the name, with the word that is missing
    pub fn untyped(&self) -> Vec<(&Decl, String)> {
        let mut found: IndexMap<(&Str, usize), Vec<(&Decl, String)>> = IndexMap::new();
        for (d, word) in self.type_words().into_iter().filter(|(d, _)| d.bare) {
            if let Some(word) = word {
                found.entry((&d.at.file, d.at.line)).or_default().push((d, word));
            }
        }
        found.retain(|_, all| all.iter().all(|(_, word)| *word == all[0].1)); // a part that is used for a number and for a list says neither
        let parts = self.parts.named.iter().filter(|d| d.bare).map(|d| (d, "part".into()));
        found.into_values().map(|mut all| all.swap_remove(0)).chain(parts).collect()
    }

    /// for check --strict: every definition says its type, and a loop is written in one way
    pub fn missing_types(&self) -> Vec<String> {
        let loops = self.parts.loops.iter().map(|(file, line)| format!("{file}:{line}: write a loop with =, `for k = list`, not `for k in list` (`in` asks: 3 in list)"));
        let types = self.untyped().into_iter().map(|(d, word)| d.told(&format!("{0} doesn't say its type: write {word} {0}", d.own_name())));
        loops.chain(types).chain(lost(&self.decls)).collect()
    }

    /// point P = 3 is a mistake: a type that is written must be right
    pub fn wrong_types(&self) -> Vec<String> {
        let mut out = vec![];
        if !self.decls.iter().any(|d| d.type_word.is_some()) {
            return out;
        }
        for (d, right) in self.type_words() {
            let (Some(said), Some(right)) = (&d.type_word, right) else { continue };
            if !agree(said, &right) {
                let right = if right == "fcn" { "a function: write fcn".into() } else { format!("{}: write {right}", a(&right)) };
                out.push(d.told(&format!("{} is called {}, but it is {right}", d.own_name(), a(said))));
            }
        }
        let is_value = |d: &&Decl| d.is(Kind::Define);
        let words: HashMap<&Str, (&Decl, &Str)> = self.decls.iter().filter(is_value).filter_map(|d| Some((d.name(), (d, d.type_word.as_ref()?)))).collect();
        let mut kinds = kinds_of(self.decls.iter().filter(is_value));
        for d in &self.decls {
            // number a = 1, and an action writes a list to it
            for (n, v, own) in d.doings().into_iter().flat_map(|x| writes(x, d.params())) {
                let Some((to, said)) = words.get(&n).filter(|(_, said)| !own.contains(&n) && &***said != "action") else { continue };
                if matches!(*v, Node::Latex(_)) || kinds.unsure(&v) || names_in(&v).iter().any(|m| own.contains(m)) {
                    continue;
                }
                let is_empty = matches!(&*v, Node::List(xs) if xs.is_empty());
                let now = if is_empty { "list".into() } else { plural(kinds.kind(&v, &[]), kinds.many(&v, &Lists::new())) };
                if !agree(said, &now) {
                    let own = to.own_name();
                    out.push(to.told(&format!(
                        "{own} is called {}, but {} writes {} to it: write var {own}, which may change its type",
                        a(said),
                        d.at,
                        a(&now)
                    )));
                }
            }
        }
        once(out)
    }
}
