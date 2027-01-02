//! The names: names.txt gives every old graph name (J_{Owned}) its source name (ownedJokers), and the graph has the names of
//! the source, for values, functions and actions alike:
//!
//! ```text
//! a           ->  a
//! roundMoney  ->  r_{oundMoney}      Desmos writes a longer name as one letter with an index; it reads the same
//! ```
//!
//! names.txt (only needed to give a graph that is taken over better names than it has), one per line (# starts a comment):
//!
//! ```text
//! = src-file | Folder title                            the folders in their order; what follows belongs there
//! = src-file | Folder title | open                     ... a folder that stands open
//! J_Owned ownedJokers                                  a name
//! J_Sell.j slot                                        a parameter / for / with name inside one definition, by the
//!                                                      whole name or its first letter
//! ~j joker                                             what such a name is called when nothing else is said (by letter)
//! > Old folder title                                   pictures, shapes and leftovers of this old folder go here
//! #1f0a93bc sell button                                the name of a picture or shape, by the stamp of its content
//! ```
use crate::build::Refused;
use crate::fragile::is_fragile;
use crate::python::{repr, split_lines, strip};
use crate::syntax::is_reserved;
use crate::tree::{Names, Str};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

/// J_Owned -> J_{Owned}; one letter stays
fn sym(s: &str) -> Str {
    let mut letters = s.chars();
    match letters.next() {
        Some(first) if !letters.as_str().is_empty() && !s.contains('{') => {
            letters.next();
            format!("{first}_{{{}}}", letters.as_str()).into()
        }
        _ => s.into(),
    }
}

/// the graph name of a source name
pub fn desmos(name: &str) -> Str {
    numbered(name, "")
}

fn numbered(name: &str, number: &str) -> Str {
    let mut letters = name.chars();
    match letters.next() {
        Some(first) if !(letters.as_str().is_empty() && number.is_empty()) => format!("{first}_{{{}{number}}}", letters.as_str()).into(),
        _ => name.into(),
    }
}

/// The graph names of parameters, loops' and `with` names: the name itself where a word is used for the first time, with a
/// number after that (locals that share a name slow each other down in Desmos). Never the name of a definition (taken)
pub struct Locals {
    taken: Names,
    given: HashMap<(Str, Str), Str>,
    numbers: HashMap<Str, usize>,
}

impl Locals {
    pub fn new(mut taken: Names) -> Self {
        taken.insert("e".into());
        Locals { taken, given: HashMap::new(), numbers: HashMap::new() }
    }

    pub fn give(&mut self, key: (Str, Str), name: &Str) -> Str {
        if matches!(&**name, "x" | "y" | "t" | "theta") {
            return if &**name == "theta" { "θ".into() } else { name.clone() };
        }
        if let Some(old) = self.given.get(&key) {
            return old.clone();
        }
        let mut new = desmos(name);
        while self.taken.contains(&new) {
            let number = self.numbers.entry(name.clone()).or_insert(1);
            *number += 1;
            new = numbered(name, &number.to_string());
        }
        self.taken.insert(new.clone());
        self.given.insert(key, new.clone());
        new
    }
}

/// a source name for a graph name nobody has named: R_{oundMoney} -> roundMoney, J_{Owned} -> jOwned
pub fn guess(old: &str) -> String {
    if old.starts_with(crate::signs::OBJECT) {
        return guess_object(old, "object");
    }
    let letters: Vec<char> = old.chars().collect();
    let name = match letters[..] {
        [first, _, ..] => first.to_lowercase().chain(letters.get(3..letters.len() - 1).unwrap_or(&[]).iter().copied()).collect(),
        _ => old.to_string(),
    };
    if is_reserved(&name) || is_fragile(&name) { name + "Value" } else { name }
}

/// \token{12}, a point: point12
pub fn guess_object(old: &str, what: &str) -> String {
    format!("{what}{}", old.trim_start_matches(crate::signs::OBJECT).trim_start_matches("_{").trim_end_matches('}'))
}

/// the same for a parameter or loop name, without the number `Locals` gave it: s_{lot12} -> slot
pub fn guess_local(old: &str) -> String {
    if old == "θ" {
        return "theta".into();
    }
    if !old.starts_with(char::is_lowercase) {
        return guess(old);
    }
    let plain = old.strip_suffix('}').map(|s| (s.trim_end_matches(|c: char| c.is_ascii_digit()), s));
    match plain {
        Some((short, whole)) if short.len() < whole.len() => {
            let kept = if short.ends_with(|c: char| c.is_ascii_alphabetic()) { short } else { whole };
            guess(&format!("{kept}}}"))
        }
        _ => guess(old),
    }
}

/// a file and the title of a folder in it
pub type Place = (Str, Str);

/// names.txt
#[derive(Clone, Default)]
pub struct NameTable {
    pub new: IndexMap<Str, Str>,
    pub place: HashMap<Str, Option<Place>>,
    pub local: HashMap<(Str, Str), Str>,
    pub letter: HashMap<Str, Str>,
    pub item: IndexMap<Str, Str>,
    pub folders: Vec<Place>,
    pub old_folder: HashMap<Str, Option<Place>>,
    pub open: HashSet<Str>,
}

impl NameTable {
    /// path: how messages call the file
    pub fn read(text: &str, path: &str) -> Result<Self, Refused> {
        let mut out = NameTable::default();
        let mut here: Option<Place> = None;
        for (n, line) in split_lines(text).into_iter().enumerate() {
            let line = strip(line.split(" # ").next().unwrap_or(line));
            if line.is_empty() || line.starts_with("# ") {
                continue;
            }
            let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = strip(rest);
            if head == "=" {
                let parts: Vec<&str> = rest.split('|').map(strip).collect();
                let place = (Str::from(parts[0]), Str::from(*parts.get(1).unwrap_or(&"")));
                if parts[2.min(parts.len())..] == ["open"] {
                    out.open.insert(place.1.clone());
                }
                if !out.folders.contains(&place) {
                    out.folders.push(place.clone());
                }
                here = Some(place);
            } else if head == ">" {
                out.old_folder.insert(rest.into(), here.clone());
            } else if let Some(letter) = head.strip_prefix('~') {
                out.letter.insert(letter.into(), rest.into());
            } else if let Some(stamp) = head.strip_prefix('#') {
                out.item.insert(stamp.into(), rest.into());
            } else if let Some((definition, own)) = head.split_once('.') {
                out.local.insert((sym(definition), sym(own)), rest.into());
            } else {
                let wrong = |what: String| Refused(format!("{path}:{}: {what}", n + 1));
                if out.new.contains_key(&sym(head)) {
                    return Err(wrong(format!("{head} is named twice")));
                }
                if !rest.starts_with(|c: char| c.is_ascii_lowercase()) || !rest.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    return Err(wrong(format!("{} is not a source name (a small letter, then letters and digits)", repr(rest))));
                }
                out.new.insert(sym(head), rest.into());
                out.place.insert(sym(head), here.clone());
            }
        }
        Ok(out)
    }

    /// the source name of a parameter / for / with name of one definition
    pub fn of_local(&self, definition: &Str, name: &Str) -> Option<Str> {
        let first: Str = name.chars().take(1).collect::<String>().into();
        let own = |n: &Str| self.local.get(&(definition.clone(), n.clone()));
        let given = own(name).or_else(|| own(&first));
        let given = given.or_else(|| self.letter.get(name).filter(|s| !s.is_empty())).or_else(|| self.letter.get(&first));
        given.cloned()
    }
}
