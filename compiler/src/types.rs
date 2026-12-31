//! What every definition of a program is: "point", "list", "fcn" ... The words stand in front of the names.
use crate::build::{Compiled, lost, once};
use crate::declaration::{Decl, Kind, Var};
use crate::graphs::{Kinds, Lists, What};
use crate::short::{kinds_of, writes};
use crate::syntax::{old_sign, today};
use crate::tree::{Node, Str, names_in};
use indexmap::IndexMap;
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Type {
    /// what it is or gives
    pub what: What,
    pub is_list: bool,
    pub params: Option<Vec<Str>>,
}

fn a(word: &str) -> String {
    format!("{} {word}", if word.starts_with('a') { "an" } else { "a" })
}

/// the word in front of a name: what a list holds, only its formula says
fn a_type(what: What, is_list: bool) -> String {
    if is_list { "list" } else { today(what.word()).unwrap_or(what.word()) }.into()
}

impl Compiled {
    fn definitions(&self) -> impl Iterator<Item = &Decl> {
        self.decls.iter().filter(|d| d.is_named() && d.body.is_some())
    }

    pub fn types(&self) -> IndexMap<Str, Type> {
        let mut kinds = kinds_of(self.definitions(), self.b.space());
        let mut out = IndexMap::new();
        for d in self.definitions() {
            let Some(body) = &d.body else { continue };
            let what = if d.is(Kind::Action) { What::Action } else { kinds.of(d.name()) };
            let own: Lists = d.params().iter().map(|p| (p.clone(), false)).collect();
            out.insert(d.name().clone(), Type { what, is_list: what != What::Action && kinds.many(body, &own), params: d.params.clone() });
        }
        out
    }

    /// the word for what a declaration is, for each one. "var": an action writes to it, and nothing in front of it says so
    pub fn type_words(&self) -> Vec<(&Decl, Option<String>)> {
        let types = self.types();
        let mut kinds = Kinds::new(self.definitions().filter_map(|d| Some((d.name().clone(), d.body.clone()?))).collect(), HashMap::new(), self.b.space());
        let mut word = |d: &Decl| {
            if d.var == Var::Found {
                return Some("var".into());
            }
            let t = types.get(d.name()).filter(|_| d.is_named())?;
            if t.what == What::Action {
                return Some("action".into());
            }
            let unsure = t.params.is_none() && d.body.as_ref().is_some_and(|x| kinds.unsure(x));
            match t.what {
                _ if unsure => None,
                What::Equation => None,
                _ if t.params.is_some() => Some("fcn".into()),
                what => Some(a_type(what, t.is_list)),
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
        let only = found.into_iter().filter_map(|(line, words)| {
            let word = if words.len() == 1 { words.into_iter().next() } else { words.into_iter().find(|word| word == "var") };
            Some((line, word?))
        });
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
        for all in found.values_mut() {
            if let Some(n) = all.iter().position(|(_, word)| word == "var") {
                all.swap(0, n);
            }
        }
        found.retain(|_, all| all[0].1 == "var" || all.iter().all(|(_, word)| *word == all[0].1)); // a part that is used for a number and for a list says neither
        let parts = self.parts.named.iter().filter(|d| d.bare).map(|d| (d, "part".into()));
        found.into_values().map(|mut all| all.swap_remove(0)).chain(parts).collect()
    }

    /// the declarations with a type in front, though an action writes to them
    pub fn changed(&self) -> Vec<&Decl> {
        let mut found: IndexMap<(&Str, usize), &Decl> = IndexMap::new();
        for d in self.decls.iter().filter(|d| d.var == Var::Found && d.type_word.is_some()) {
            found.insert((&d.at.file, d.at.line), d);
        }
        found.into_values().collect()
    }

    /// for check --strict: every definition says its type, in the words of today, and a loop is written in one way
    pub fn missing_types(&self) -> Vec<String> {
        let loops = self.parts.loops.iter().map(|(file, line)| format!("{file}:{line}: write a loop with =, `for k = list`, not `for k in list` (`in` asks: 3 in list)"));
        let types = self.untyped().into_iter().map(|(d, word)| d.told(&format!("{0} doesn't say its type: write {word} {0}", d.own_name())));
        let words = self.parts.words.iter().filter_map(|(file, line, word)| Some(format!("{file}:{line}: {}", old_sign(word).map(String::from).or_else(|| Some(format!("write {}, not {word}", today(word)?)))?)));
        let changed = self.changed().into_iter().map(|d| d.told(&format!("an action changes {0}: write var {0}, not {1}", d.own_name(), d.type_word.as_deref().unwrap_or(""))));
        loops.chain(words).chain(types).chain(changed).chain(lost(&self.decls, self.b.space())).collect()
    }

    /// point P = 3 is a mistake: a type that is written must be right
    pub fn wrong_types(&self) -> Vec<String> {
        let mut out = vec![];
        if !self.decls.iter().any(|d| d.type_word.is_some()) {
            return out;
        }
        for (d, right) in self.type_words() {
            let (Some(said), Some(right)) = (&d.type_word, right) else { continue };
            if said[..] != right && right != "var" {
                let right = if right == "fcn" { "a function: write fcn".into() } else { format!("{}: write {right}", a(&right)) };
                out.push(d.told(&format!("{} is called {}, but it is {right}", d.own_name(), a(said))));
            }
        }
        let is_value = |d: &&Decl| d.is(Kind::Define);
        let words: HashMap<&Str, (&Decl, &Str)> = self.decls.iter().filter(is_value).filter_map(|d| Some((d.name(), (d, d.type_word.as_ref()?)))).collect();
        let mut kinds = kinds_of(self.decls.iter().filter(is_value), self.b.space());
        for d in &self.decls {
            // number a = 1, and an action writes a list to it
            for (n, v, own) in d.doings().into_iter().flat_map(|x| writes(x, d.params())) {
                let Some((to, said)) = words.get(&n).filter(|(_, said)| !own.contains(&n) && &***said != "action") else { continue };
                if matches!(*v, Node::Latex(_)) || kinds.unsure(&v) || names_in(&v).iter().any(|m| own.contains(m)) {
                    continue;
                }
                let now = a_type(kinds.kind(&v, &[]), kinds.many(&v, &Lists::new()));
                if said[..] != now {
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
