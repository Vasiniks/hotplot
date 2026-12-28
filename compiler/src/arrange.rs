//! For an import: definitions and drawings that belong together -> enum, table, record and `when` blocks, and plain names ->
//! dotted ones. groups.rs the other way round.
use crate::declaration::{Decl, Field, Kind, Var};
use crate::groups::{resized, uneven};
use crate::syntax::bind;
use crate::tree::{Names, Node, Str, Tree, name, over, set, with_bound};
use Node::*;
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

/// Where declarations stand in a file. The declarations themselves stay in one list, and this has their numbers
pub enum Slot {
    One(usize),
    Folder(usize, Vec<Slot>),
    /// an enum, table or record with its name; the names of its rows
    Group(Kind, Str, Vec<Slot>, Option<Vec<Str>>),
    When(Tree, Vec<Slot>),
}

/// everything that stands in some places, groups and blocks too
pub fn each_slot<'a>(slots: &'a mut [Slot], f: &mut dyn FnMut(&mut Slot)) {
    for slot in slots {
        f(slot);
        if let Slot::Folder(_, items) | Slot::Group(_, _, items, _) | Slot::When(_, items) = slot {
            each_slot(items, f);
        }
    }
}

/// the words of a name without the last one: handTypeBaseChips -> [hand, Type, Base]
fn start_of(name: &str) -> Vec<&str> {
    let mut starts = vec![0];
    starts.extend(name.char_indices().filter(|(at, c)| *at > 0 && c.is_ascii_uppercase()).map(|(at, _)| at));
    if !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return vec![];
    }
    starts.windows(2).map(|w| &name[w[0]..w[1]]).collect()
}

/// how many values a list has
fn size(d: &Decl) -> Option<usize> {
    if let Some(List(xs)) = d.body.as_deref() { Some(xs.len()) } else { None }
}

fn is_bare(d: &Decl) -> bool {
    d.is(Kind::Define) && d.fields.is_empty() && d.slider.is_empty() && !d.shown && !d.has_params()
}

struct Run {
    kind: Kind,
    first: usize,
    last: usize,
    name: String,
}

/// stretches of definitions whose names start alike and that fit(before, next); notes: notes may stand among them
fn runs(kind: Kind, items: &[&Decl], notes: bool, fits: &dyn Fn(Option<&Decl>, &Decl) -> bool) -> Vec<Run> {
    let mut out: Vec<(usize, usize, Vec<&str>)> = vec![];
    let mut is_open = false;
    for (n, d) in items.iter().enumerate() {
        if d.is(Kind::Note) && notes {
            continue;
        }
        let words = if is_bare(d) && fits(None, d) { start_of(d.name()) } else { vec![] };
        if let Some((_, last, start)) = out.last_mut().filter(|_| is_open) {
            let alike = start.iter().zip(&words).take_while(|(a, b)| a == b).count();
            if alike > 0 && fits(Some(items[*last]), d) {
                *last = n;
                start.truncate(alike);
                continue;
            }
        }
        is_open = !words.is_empty();
        if is_open {
            out.push((n, n, words));
        }
    }
    out.into_iter().filter(|(a, b, _)| b > a).map(|(first, last, start)| Run { kind, first, last, name: start.concat() }).collect()
}

/// a whole number a constant has
fn count_of(d: &Decl) -> Option<u64> {
    match d.body.as_deref() {
        Some(Num(n)) if d.var == Var::No && n.bytes().all(|b| b.is_ascii_digit()) => n.parse().ok(),
        _ => None,
    }
}

pub struct Arranger<'a> {
    /// every declaration, the ticker too
    pub decls: &'a mut [Decl],
    /// names no group may have
    pub taken: Names,
    /// the names an action writes, with the actions it runs
    pub writes: &'a dyn Fn(&Tree) -> Names,
}

impl Arranger<'_> {
    /// the declarations of one folder with groups in it
    pub fn arrange(&mut self, items: Vec<usize>) -> Vec<Slot> {
        let mut changed_by: HashMap<Str, HashSet<usize>> = HashMap::new(); // {list: the declarations that change its length}
        for (n, d) in self.decls.iter().enumerate() {
            for name in d.doings().into_iter().flat_map(resized) {
                changed_by.entry(name).or_default().insert(n);
            }
        }
        let is_number = |x: &Tree| matches!(&**x, Num(_)) || matches!(&**x, Neg(a) if matches!(**a, Num(_)));
        let is_enum = |a: Option<&Decl>, d: &Decl| count_of(d).is_some_and(|n| a.is_none_or(|a| count_of(a).is_some_and(|before| n == before + 1)));
        let is_table = |a: Option<&Decl>, d: &Decl| {
            let fits = d.var == Var::No && size(d).is_some_and(|n| n > 2) && a.is_none_or(|a| size(a) == size(d));
            fits && matches!(d.body.as_deref(), Some(List(xs)) if xs.iter().all(is_number))
        };
        // the same actions change their length
        let is_record = |a: Option<&Decl>, d: &Decl| {
            d.var != Var::No && size(d).is_some() && changed_by.get(d.name()).is_some_and(|by| a.is_none_or(|a| changed_by.get(a.name()) == Some(by)))
        };
        let own: Vec<&Decl> = items.iter().map(|n| &self.decls[*n]).collect();
        let mut found = runs(Kind::Enum, &own, true, &is_enum);
        found.retain(|r| r.last - r.first > 1 && count_of(own[r.first]).is_some_and(|n| n < 2));
        found.extend(runs(Kind::Table, &own, false, &is_table));
        found.extend(runs(Kind::Record, &own, true, &is_record));
        found.sort_by_key(|r| (r.first as isize - r.last as isize, r.first));
        let mut groups: HashMap<usize, Run> = HashMap::new();
        for r in found {
            let lists: Vec<Str> = own[r.first..=r.last].iter().filter(|d| d.is(Kind::Define)).map(|d| d.name().clone()).collect();
            let name = Str::from(&*r.name);
            let is_split = |n: &Str| n[name.len()..].starts_with(|c: char| c.is_ascii_uppercase());
            let is_uneven = || r.kind == Kind::Record && !uneven(self.decls.iter(), &IndexMap::from([(name.clone(), lists.clone())]), self.writes).is_empty();
            if self.taken.contains(&name) || !lists.iter().all(is_split) || is_uneven() {
                continue;
            }
            self.taken.insert(name);
            groups.insert(r.first, r);
        }
        let (mut out, mut items, mut n) = (vec![], items.into_iter().map(Slot::One), 0);
        while let Some(slot) = items.next() {
            let Some(r) = groups.remove(&n) else {
                out.push(slot);
                n += 1;
                continue;
            };
            let inside = std::iter::once(slot).chain(items.by_ref().take(r.last - r.first)).collect();
            out.push(Slot::Group(r.kind, r.name.into(), inside, None));
            n = r.last + 1;
        }
        self.blocks(out)
    }

    /// where a drawing says whether it is there
    fn shown(&mut self, slot: &Slot) -> Option<&mut Tree> {
        let Slot::One(n) = slot else { return None };
        let d = &mut self.decls[*n];
        match d.kind {
            Kind::Image => if let Field::Tree(x) = d.fields.get_mut("center")? { Some(x) } else { None },
            kind => d.body.as_mut().filter(|_| kind == Kind::Draw || d.shown),
        }
    }

    /// the condition a drawing hangs on, and the rest of it
    fn first_condition(&mut self, slot: &Slot) -> Option<(Tree, Tree)> {
        match &**self.shown(slot)? {
            When(cases, None) => if let [(c, v)] = &cases[..] && matches!(**c, Compare(..)) { Some((c.clone(), v.clone())) } else { None },
            _ => None,
        }
    }

    /// may stand in the middle of a `when` block without being a part of it
    fn is_neutral(&self, slot: &Slot) -> bool {
        matches!(slot, Slot::One(n) if matches!(self.decls[*n].kind, Kind::Note | Kind::Define) && !self.decls[*n].shown)
    }

    /// three or more drawings after each other with the same condition -> a `when` block (and again inside it)
    fn blocks(&mut self, items: Vec<Slot>) -> Vec<Slot> {
        let (mut out, mut items) = (vec![], std::collections::VecDeque::from(items));
        while let Some(slot) = items.pop_front() {
            let (mut last, mut many) = (0, 1); // last: how many more belong to it
            let condition = self.first_condition(&slot).map(|(c, _)| c);
            for (m, other) in items.iter().enumerate().take_while(|_| condition.is_some()) {
                if self.first_condition(other).map(|(c, _)| c) == condition {
                    (last, many) = (m + 1, many + 1);
                } else if !self.is_neutral(other) {
                    break;
                }
            }
            let Some(condition) = condition.filter(|_| many >= 3) else {
                out.push(slot);
                continue;
            };
            let inside: Vec<Slot> = std::iter::once(slot).chain(items.drain(..last)).collect();
            for slot in &inside {
                if let Some((_, rest)) = self.first_condition(slot)
                    && let Some(x) = self.shown(slot)
                {
                    *x = rest;
                }
            }
            out.push(Slot::When(condition, self.blocks(inside)));
        }
        out
    }
}

/// plain names -> dotted ones; `->` for every list of a record -> held.add and held.keep, where they are the same
#[derive(Default)]
pub struct Dot {
    /// {a definition: (its group, its name in there)}
    part: HashMap<Str, (Str, Str)>,
    /// {a record: its definitions}
    lists: HashMap<Str, Vec<Str>>,
}

impl Dot {
    pub fn new(files: &mut IndexMap<String, Vec<Slot>>, decls: &[Decl]) -> Self {
        let mut out = Dot::default();
        for slots in files.values_mut() {
            each_slot(slots, &mut |slot| {
                let Slot::Group(kind, group, items, _) = slot else { return };
                let defined = |slot: &Slot| if let Slot::One(n) = slot && decls[*n].is(Kind::Define) { Some(decls[*n].name().clone()) } else { None };
                let names: Vec<Str> = items.iter().filter_map(defined).collect();
                for n in &names {
                    let p = &n[group.len()..];
                    out.part.insert(n.clone(), (group.clone(), format!("{}{}", p[..1].to_lowercase(), &p[1..]).into()));
                }
                if *kind == Kind::Record {
                    out.lists.insert(group.clone(), names);
                }
            });
        }
        out
    }

    /// a definition as it is called in its group
    pub fn short_name(&self, n: &Str) -> Option<Str> {
        self.part.get(n).map(|(_, part)| part.clone())
    }

    /// own: the names that mean something else here
    pub fn go(&self, x: &Tree, own: &[Str]) -> Tree {
        match &**x {
            Name(n) if !own.contains(n) => match self.part.get(n).filter(|(group, _)| !own.contains(group)) {
                Some((group, part)) => Tree::new(Member(name(group.clone()), part.clone())),
                None => x.clone(),
            },
            Group(xs) => self.statements(xs, own),
            Set(n, v) => {
                let path = self.part.get(n).filter(|(group, _)| !own.contains(group)).map(|(group, part)| Str::from(format!("{group}.{part}")));
                set(path.unwrap_or_else(|| n.clone()), self.go(v, own))
            }
            For(a, binds) | With(a, binds) => {
                let inner = binds.iter().map(|(n, v)| (n.clone(), self.go(v, own))).collect();
                bind(matches!(**x, For(..)), self.go(a, &with_bound(own, binds)), inner)
            }
            _ => over(x, &mut |y| self.go(y, own)),
        }
    }

    fn statements(&self, xs: &[Tree], own: &[Str]) -> Tree {
        let (mut out, mut n) = (vec![], 0);
        while n < xs.len() {
            let whole = self.whole_record(&xs[n..], own);
            n += whole.as_ref().map_or(1, |(_, many)| *many);
            out.push(whole.map_or_else(|| self.go(&xs[n - 1], own), |(x, _)| x));
        }
        if out.len() == 1 && xs.len() > 1 { out.remove(0) } else { Tree::new(Group(out)) }
    }

    /// add or keep, if the next steps write every list of a record in the same way: (that, how many steps it stands for)
    fn whole_record(&self, xs: &[Tree], own: &[Str]) -> Option<(Tree, usize)> {
        let Set(first, _) = &*xs[0] else { return None };
        let (group, _) = self.part.get(first).filter(|(group, _)| !own.contains(group))?;
        let lists = self.lists.get(group).filter(|lists| !lists.is_empty() && lists.len() <= xs.len())?;
        let written = |(x, list): (&Tree, &Str)| if let Set(n, v) = &**x && n == list { Some(v.clone()) } else { None };
        let values: Vec<Tree> = xs.iter().zip(lists).map(written).collect::<Option<_>>()?;
        let is_list = |x: &Tree, list: &Str| matches!(&**x, Name(n) if n == list);
        let kept = |(v, list): (&Tree, &Str)| match &**v {
            At(a, which) if is_list(a, list) => if let [c] = &which[..] { Some(c.clone()) } else { None },
            _ => None,
        };
        let added = |(v, list): (&Tree, &Str)| match &**v {
            Builtin(f, given, _) if &**f == "join" => if let [a, new] = &given[..] && is_list(a, list) { Some((self.part[list].1.clone(), self.go(new, own))) } else { None },
            _ => None,
        };
        if let Some(conditions) = values.iter().zip(lists).map(kept).collect::<Option<Vec<Tree>>>()
            && conditions.iter().all(|c| *c == conditions[0])
        {
            return Some((Tree::new(Keep(group.clone(), self.go(&conditions[0], own))), lists.len()));
        }
        let given = values.iter().zip(lists).map(added).collect::<Option<_>>()?;
        Some((Tree::new(Add(group.clone(), given)), lists.len()))
    }
}
