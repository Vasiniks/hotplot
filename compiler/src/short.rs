//! Yes/no values: the short forms of the source -> what Desmos has for them.
//!
//! A yes/no value is 1 or 0. Desmos can only test a comparison, so (docs/design.md, "What yes/no values become"):
//!
//! ```text
//! as a value                                          as a condition
//! a > b          {a>b:1,0}                            a>b
//! a != b         {a=b:0,1}                            {a=b:0,1}=1
//! not a          {a:0,1}                              a=0 for a name, function or list of yes/no values; else {a:0,1}=1
//! a and b        {a: b, 0}                            {a:b,0}=1, but `if a and b then v` is {a:{b:v}}
//! a or b         {a:1, b}                             {a:1,b}=1
//! canBuy         canBuy                               canBuy=1
//! yes, no        1, 0
//! ```
//!
//! A formula without short forms comes out as it went in. The way back, for an imported graph, is shorten.rs.
use crate::check::sets_of;
use crate::declaration::{Decl, Field, Kind, Var};
use crate::graphs::{Kinds, Lists, What};
use crate::groups::{Told, resolve, uneven};
use crate::python::{head, len};
use crate::room;
use crate::syntax::{bind, not_a_value, show, show_in};
use crate::tree::{Binds, Names, Node, Sign, Str, Tree, any, bound_names, builtin, compare, names_in, num, over, when, with_bound};
use Node::*;
use indexmap::IndexMap;
use std::collections::HashMap;

/// names that are no definitions, and what they can be: see `Flags::grade`
pub type Env = HashMap<Str, u8>;
/// everything a name can be: [(formula, names of its own)]
pub type Held = HashMap<Str, Vec<(Tree, Vec<Str>)>>;

/// and, or, not, != and in
pub fn is_logic(x: &Node) -> bool {
    matches!(x, And(_) | Or(_) | Not(_) | Differs(..) | In(..))
}

/// as a condition on its own: a name, a call, list[n]
pub fn is_plain(x: &Node) -> bool {
    matches!(x, Name(_) | Call(..) | Builtin(..) | At(..))
}

pub fn is_bit(x: &Node) -> bool {
    x.is_one() || x.is_zero()
}

/// is never below 0 when its values aren't
fn keeps_counts(f: &str) -> bool {
    matches!(f, "total" | "max" | "min" | "join" | "sort" | "shuffle" | "unique" | "floor" | "ceil" | "round" | "count" | "sign")
}

/// the parts of a * b * c
fn factors(x: &Tree) -> Vec<&Tree> {
    let (mut out, mut at) = (vec![], x);
    while let Op('*', a, b, _) = &**at {
        out.push(b);
        at = a;
    }
    out.push(at);
    out
}

/// Which definitions are yes/no values
pub struct Flags {
    /// those declared as such
    pub given: Names,
    pub names: Names,
    /// what is never below 0
    counts: Names,
}

impl Flags {
    /// held: what may be a yes/no value; everything: all definitions, for what is never below 0
    pub fn new(held: &Held, given: Names, everything: &Held) -> Self {
        let mut flags = Flags { names: held.keys().chain(&given).cloned().collect(), counts: everything.keys().cloned().collect(), given };
        loop {
            let is_out = |n: &&Str| !everything[*n].iter().all(|(x, own)| flags.count(x, own));
            let out: Vec<Str> = flags.counts.iter().filter(is_out).cloned().collect();
            if out.is_empty() {
                break;
            }
            out.iter().for_each(|n| _ = flags.counts.remove(n));
        }
        loop {
            // drop what can be another number, then what nothing shows to be yes/no
            let env = |own: &[Str]| own.iter().map(|n| (n.clone(), 0)).collect::<Env>();
            let is_out = |n: &&Str| !flags.given.contains(*n) && !held[*n].iter().all(|(x, own)| flags.grade(x, &env(own)) > 0);
            let out: Vec<Str> = flags.names.iter().filter(is_out).cloned().collect();
            if !out.is_empty() {
                out.iter().for_each(|n| _ = flags.names.remove(n));
                continue;
            }
            let mut sure = flags.given.clone();
            loop {
                let is_more = |n: &&Str| {
                    if sure.contains(*n) {
                        return false;
                    }
                    let ways = &held[*n];
                    let switched = |bit: fn(&Node) -> bool| ways[1..].iter().any(|(x, _)| bit(x)); // on and off
                    ways.iter().any(|(x, own)| shown(x, &sure, own)) || switched(Node::is_one) && switched(Node::is_zero)
                };
                let more: Vec<Str> = flags.names.iter().filter(is_more).cloned().collect();
                if more.is_empty() {
                    break;
                }
                sure.extend(more);
            }
            if sure == flags.names {
                return flags;
            }
            flags.names = sure;
        }
    }

    /// 0: can be any number; 1: only 0 or 1 is written there; 2: a yes/no value
    pub fn grade(&self, x: &Tree, env: &Env) -> u8 {
        let Some(_room) = room::enter() else { return 0 };
        let named = |n: &Str| 2 * u8::from(self.names.contains(n));
        let all = |mut xs: Box<dyn Iterator<Item = &Tree> + '_>| if xs.all(|v| self.grade(v, env) > 0) { 2 } else { 0 };
        let most = |xs: &[&Tree]| {
            let grades: Vec<u8> = xs.iter().map(|y| self.grade(y, env)).collect();
            if grades.contains(&0) { 0 } else { grades.into_iter().max().unwrap_or(0) }
        };
        match &**x {
            Num(_) => u8::from(is_bit(x)),
            Compare(..) | Word("yes" | "no") => 2,
            _ if is_logic(x) => 2,
            Name(n) => env.get(n).copied().unwrap_or_else(|| named(n)),
            Call(f, ..) => named(f),
            When(cases, other) => all(Box::new(cases.iter().map(|(_, v)| v).chain(other))),
            Match(_, cases, other) => all(Box::new(cases.iter().map(|(_, v)| v).chain(other))),
            At(a, _) => self.grade(a, env),
            For(a, binds) | With(a, binds) => self.grade(a, &self.inside(binds, env)),
            Op('-', a, b, _) if a.is_one() => self.grade(b, env), // 1 - seen
            Op('*', ..) => most(&factors(x)),
            List(xs) => most(&xs.iter().collect::<Vec<_>>()),
            Builtin(f, xs, _) => match (&**f, &xs[..]) {
                ("sign", [y, ..]) if self.count(y, &env.keys().cloned().collect::<Vec<_>>()) => 2, // the sign of a count
                ("join" | "max" | "min", [_, ..]) => most(&xs.iter().collect::<Vec<_>>()), // made of their values
                ("sort" | "shuffle" | "unique" | "random" | "repeat", [y, ..]) => self.grade(y, env),
                _ => 0,
            },
            _ => 0,
        }
    }

    /// is this never below 0? own: names that are not definitions
    fn count(&self, x: &Tree, own: &[Str]) -> bool {
        let Some(_room) = room::enter() else { return false };
        match &**x {
            Compare(..) | Num(_) | Word(_) | Abs(_) => true,
            _ if is_logic(x) => true,
            Name(n) | Call(n, ..) => self.counts.contains(n) && !own.contains(n),
            Builtin(f, xs, _) => &**f == "length" || keeps_counts(f) && xs.iter().all(|y| self.count(y, own)),
            Member(a, part) => &**part == "length" || &**part == "total" && self.count(a, own),
            At(a, _) => self.count(a, own),
            For(a, binds) | With(a, binds) => self.count(a, &with_bound(own, binds)),
            When(cases, other) => cases.iter().map(|(_, v)| v).chain(other).all(|v| self.count(v, own)),
            List(xs) => xs.iter().all(|y| self.count(y, own)),
            Op('+' | '*' | '/', ..) => {
                let mut at = x;
                while let Op('+' | '*' | '/', a, b, _) = &**at {
                    if !self.count(b, own) {
                        return false;
                    }
                    at = a;
                }
                self.count(at, own)
            }
            _ => false,
        }
    }

    /// the names of a `for` / `with` body
    pub fn inside(&self, binds: &Binds, env: &Env) -> Env {
        let mut out = env.clone();
        out.extend(binds.iter().map(|(n, v)| (n.clone(), self.grade(v, env))));
        out
    }
}

/// does this formula itself make it yes/no (not only a bare 0 or 1)?
fn shown(x: &Tree, sure: &Names, own: &[Str]) -> bool {
    let Some(_room) = room::enter() else { return false };
    match &**x {
        Compare(..) | When(..) | Match(..) | Word(_) => true,
        _ if is_logic(x) => true,
        Name(n) | Call(n, ..) if sure.contains(n) && !own.contains(n) => true,
        At(a, _) | For(a, _) | With(a, _) => shown(a, sure, own),
        Op('-', _, b, _) => shown(b, sure, own),
        Builtin(f, ..) if &**f == "sign" => true,
        Op('*', ..) => factors(x).into_iter().any(|y| shown(y, sure, own)),
        List(_) | Op(..) | Call(..) | Builtin(..) => x.children().into_iter().any(|y| shown(y, sure, own)),
        _ => false,
    }
}

/// Writes the short forms out
pub struct Expand<'a> {
    flags: &'a Flags,
    /// [(message, the name it is about)]
    problems: Vec<(String, Option<Str>)>,
    /// yes/no values that stand as places in a list: the name, if they have one
    places: Vec<Option<Str>>,
    /// a condition that is an action, of an imported graph
    pub strange: Option<String>,
}

fn list_of_ones(x: Tree, otherwise: Tree) -> Tree {
    when(x, num("1"), Some(otherwise))
}

impl<'a> Expand<'a> {
    pub fn new(flags: &'a Flags) -> Self {
        Expand { flags, problems: vec![], places: vec![], strange: None }
    }

    /// a formula; drawn: `y = x^2`, whose comparison is the curve or area itself
    pub fn whole(&mut self, x: &Tree, env: &Env, drawn: bool) -> Tree {
        match &**x {
            Compare(..) if drawn => self.cond(x, env),
            For(a, binds) | With(a, binds) if drawn => {
                let a = self.whole(a, &self.flags.inside(binds, env), true);
                bind(matches!(**x, For(..)), a, self.bound(binds, env))
            }
            _ => self.value(x, env),
        }
    }

    fn bound(&mut self, binds: &Binds, env: &Env) -> Binds {
        binds.iter().map(|(n, v)| (n.clone(), self.value(v, env))).collect()
    }

    fn cond(&mut self, x: &Tree, env: &Env) -> Tree {
        match &**x {
            Compare(a, rest) => {
                let a = self.value(a, env);
                return Tree::new(Compare(a, rest.iter().map(|(sign, b)| (*sign, self.value(b, env))).collect()));
            }
            In(..) => return self.found(x, Sign::More, env),
            Latex(_) => return x.clone(),
            Not(a) if matches!(**a, In(..)) => return self.found(a, Sign::Equal, env),
            Not(a) if is_plain(a) => {
                self.sure(a, env);
                return compare(self.value(a, env), Sign::Equal, num("0"));
            }
            _ if is_logic(x) => {}
            _ => self.sure(x, env),
        }
        compare(self.value(x, env), Sign::Equal, num("1"))
    }

    /// how many of the list are it: more than none
    fn found(&mut self, x: &Tree, sign: Sign, env: &Env) -> Tree {
        let In(a, list) = &**x else { return x.clone() };
        let same = builtin("total", vec![compare(list.clone(), Sign::Equal, a.clone())]);
        compare(self.value(&same, env), sign, num("0"))
    }

    fn sure(&mut self, x: &Tree, env: &Env) {
        if self.flags.grade(x, env) == 2 {
            return;
        }
        if let Some(y) = not_a_value(x) {
            self.strange.get_or_insert(y);
        }
        let s = show(x);
        let s = if len(&s) < 50 { s } else { format!("{}...", head(&s, 47)) };
        let about = x.own_name().filter(|n| !env.contains_key(*n)).cloned();
        self.problems.push((format!("a condition compares two values: {s} is not a yes/no value (write `... > 0` or `... == 1`)"), about));
    }

    fn value(&mut self, x: &Tree, env: &Env) -> Tree {
        let Some(_room) = room::enter() else { return x.clone() };
        match &**x {
            Word("yes") => num("1"),
            Word("no") => num("0"),
            Compare(..) | In(..) => list_of_ones(self.cond(x, env), num("0")),
            Builtin(f, xs, _) if &**f == "clamp" => {
                let [v, low, high] = &xs[..] else {
                    self.problems.push((format!("clamp takes 3 values, not {}: clamp(value, lowest, highest)", xs.len()), None));
                    return num("0");
                };
                let least = builtin("max", vec![self.value(v, env), self.value(low, env)]);
                builtin("min", vec![least, self.value(high, env)])
            }
            Differs(a, b) => {
                let same = compare(self.value(a, env), Sign::Equal, self.value(b, env));
                when(same, num("0"), Some(num("1")))
            }
            Not(a) => when(self.cond(a, env), num("0"), Some(num("1"))),
            And(xs) | Or(xs) => {
                let is_and = matches!(**x, And(_));
                for y in xs {
                    if !matches!(**y, Compare(..) | Latex(_)) && !is_logic(y) {
                        self.sure(y, env);
                    }
                }
                let last = match &xs[1..] {
                    [one] => one.clone(),
                    more => Tree::new(if is_and { And(more.to_vec()) } else { Or(more.to_vec()) }),
                };
                let v = self.value(&last, env);
                let first = self.cond(&xs[0], env);
                if is_and {
                    return when(first, v, Some(num("0")));
                }
                match &*v {
                    When(cases, other) => Tree::new(When([&[(first, num("1"))], &cases[..]].concat(), other.clone())),
                    _ => list_of_ones(first, v),
                }
            }
            When(cases, other) => {
                let other = other.as_ref().map(|v| self.value(v, env));
                if let [(c, v)] = &cases[..]
                    && let And(all) = &**c
                    && is_small(other.as_ref())
                {
                    let v = self.value(v, env);
                    return all.iter().rev().fold(v, |v, c| when(self.cond(c, env), v, other.clone()));
                }
                Tree::new(When(cases.iter().map(|(c, v)| (self.cond(c, env), self.value(v, env))).collect(), other))
            }
            Match(of, cases, other) => {
                let mut out = vec![];
                for (keys, v) in cases {
                    for y in keys {
                        let same = compare(self.value(of, env), Sign::Equal, self.value(y, env));
                        out.push((same, self.value(v, env)));
                    }
                }
                Tree::new(When(out, other.as_ref().map(|v| self.value(v, env))))
            }
            At(a, xs) => {
                let a = self.value(a, env);
                Tree::new(At(a, xs.iter().map(|y| self.which(y, env)).collect()))
            }
            For(a, binds) | With(a, binds) => {
                let a = self.value(a, &self.flags.inside(binds, env));
                bind(matches!(**x, For(..)), a, self.bound(binds, env))
            }
            _ => over(x, &mut |y| self.value(y, env)),
        }
    }

    /// what stands in list[ ]: places, or a condition that picks. [k > 2 for k = other] answers yes or no for each: it picks, too
    fn which(&mut self, x: &Tree, env: &Env) -> Tree {
        if matches!(**x, Compare(..)) || is_logic(x) {
            return self.cond(x, env);
        }
        let only = if let List(xs) = &**x && let [one] = &xs[..] { one } else { x };
        if matches!(&**only, For(a, _) if matches!(**a, Compare(..)) || is_logic(a)) {
            return compare(self.value(x, env), Sign::Equal, num("1"));
        }
        if !matches!(**x, Num(_)) && self.flags.grade(x, env) == 2 {
            self.places.push(if let Name(n) = &**x { Some(n.clone()) } else { None });
        }
        self.value(x, env)
    }
}

/// an `else` that may be written twice: none, a number, a name
pub fn is_small(x: Option<&Tree>) -> bool {
    x.is_none_or(|x| match &**x {
        Num(_) | Name(_) | Word(_) => true,
        Neg(a) => is_small(Some(a)),
        _ => false,
    })
}

/// What every definition is and what the actions write to it. A `var` that starts as a bare 0 or 1 is a number (only when
/// literal is set, for an import, it may be a yes/no value that nobody declared)
pub fn held<'a>(decls: impl Iterator<Item = &'a Decl> + Clone, literal: bool) -> Held {
    let is_it = |d: &&Decl| d.is(Kind::Define) && d.slider.is_empty() && (literal || d.var == Var::No || !d.body.as_ref().is_some_and(bits));
    let mut out: Held = decls.clone().filter(is_it).filter_map(|d| Some((d.name().clone(), vec![(d.body.clone()?, d.params().to_vec())]))).collect();
    for d in decls {
        for x in d.doings() {
            for (n, v, own) in writes(x, d.params()) {
                if let Some(ways) = out.get_mut(&n) {
                    ways.push((v, own));
                }
            }
            crate::tree::each(x, |y| {
                if matches!(**y, Latex(_)) {
                    names_in(y).iter().for_each(|n| _ = out.remove(n)); // an action kept as Desmos wrote it
                }
            });
        }
    }
    out
}

fn bits(x: &Tree) -> bool {
    is_bit(x) || matches!(&**x, List(xs) if !xs.is_empty() && xs.iter().all(bits))
}

/// `var open = no`, `var seen = [no, no]`: the start value makes a variable yes/no
fn says_yes_no(x: &Tree) -> bool {
    matches!(**x, Word("yes" | "no")) || matches!(&**x, List(xs) if !xs.is_empty() && xs.iter().all(says_yes_no))
}

fn flags_of(decls: &[Decl]) -> Flags {
    let says = |d: &&Decl| d.is(Kind::Define) && d.var != Var::No && d.body.as_ref().is_some_and(says_yes_no);
    let given: Names = decls.iter().filter(says).map(|d| d.name().clone()).collect();
    let mut some = held(decls.iter(), false);
    some.retain(|n, _| !given.contains(n));
    Flags::new(&some, given, &held(decls.iter(), true))
}

/// [(name, value, the names around it that are no definitions)] of an action
pub fn writes(x: &Tree, own: &[Str]) -> Vec<(Str, Tree, Vec<Str>)> {
    let mut out = vec![];
    if any(x, |y| matches!(**y, Set(..))) {
        find_writes(x, own, &mut out);
    }
    out
}

fn find_writes(x: &Tree, own: &[Str], out: &mut Vec<(Str, Tree, Vec<Str>)>) {
    let Some(_room) = room::enter() else { return };
    if let Set(n, v) = &**x {
        out.push((n.clone(), v.clone(), own.to_vec()));
    }
    let more = [own, &bound_names(x)].concat();
    x.children().into_iter().for_each(|y| find_writes(y, &more, out));
}

/// names that are no definitions, for `searched`
#[derive(Clone, Default)]
struct Own {
    lists: Lists,
    /// parameters: whether they are lists isn't known
    unknown: Names,
}

/// what is wrong with `a in b`: a isn't one number or b isn't a list
fn searched(x: &Tree, kinds: &mut Kinds, own: &Own, out: &mut Vec<String>) {
    if !any(x, |y| matches!(**y, In(..))) {
        return;
    }
    if let For(a, binds) | With(a, binds) = &**x {
        let mut inner = own.clone();
        for (n, v) in binds {
            let many = matches!(**x, With(..)) && kinds.many(v, &own.lists);
            inner.lists.insert(n.clone(), many);
            inner.unknown.remove(n);
        }
        searched(a, kinds, &inner, out);
        binds.iter().for_each(|(_, v)| searched(v, kinds, own, out));
        return;
    }
    if let In(one, list) = &**x {
        let (a, b) = (show_in(one, 30), show_in(list, 30));
        let sure = |y: &Tree| !names_in(y).iter().any(|n| own.unknown.contains(n));
        let names: Vec<Str> = own.lists.keys().chain(&own.unknown).cloned().collect();
        if matches!(**one, Compare(..)) || is_logic(one) {
            out.push(format!("{a} is yes or no: `in` looks for a number"));
        } else if sure(one) && kinds.many(one, &own.lists) {
            out.push(format!("{a} is a list, and `in` asks about one value: [k in {b} for k = {a}] asks about each"));
        } else if sure(one) && let what @ (What::Point | What::Shape | What::Color | What::Matrix | What::Equation) = kinds.kind(one, &names) {
            out.push(format!("{a} is a {}: `in` can only look for a number", what.word()));
        }
        if sure(list) && !kinds.many(list, &own.lists) {
            out.push(format!("after `in` stands a list, and {b} is not one"));
        }
    }
    x.children().into_iter().for_each(|y| searched(y, kinds, own, out));
}

/// the definitions and actions with a value, by name
pub fn kinds_of<'a>(decls: impl Iterator<Item = &'a Decl>, space: bool) -> Kinds {
    let (mut trees, mut params) = (HashMap::new(), HashMap::new());
    for d in decls.filter(|d| matches!(d.kind, Kind::Define | Kind::Action)) {
        if let Some(body) = &d.body {
            trees.insert(d.name().clone(), body.clone());
            params.insert(d.name().clone(), d.params().to_vec());
        }
    }
    Kinds::new(trees, params, space)
}

/// every short form of a source into its formula, in place (`said`: what stood there): [(the declaration's number, message)]
pub fn expand_all(decls: &mut [Decl]) -> Told {
    let mut bad = resolve(decls);
    let flags = flags_of(decls);
    let mut kinds = kinds_of(decls.iter(), false);
    let defined: Names = decls.iter().filter(|d| matches!(d.kind, Kind::Define | Kind::Action)).map(|d| d.name().clone()).collect();
    for (at, d) in decls.iter_mut().enumerate() {
        let mut e = Expand::new(&flags);
        let own = Own { lists: Lists::new(), unknown: d.params().iter().cloned().collect() };
        let (params, env) = (d.params().to_vec(), d.params().iter().map(|p| (p.clone(), 0)).collect::<Env>());
        d.said = Some(Box::new(d.clone()));
        let drawn = d.is(Kind::Draw);
        let fields = d.fields.values_mut().filter_map(|v| if let Field::Tree(x) = v { Some((x, false)) } else { None });
        for (x, drawn) in d.body.iter_mut().map(|x| (x, drawn)).chain(d.slider.iter_mut().map(|x| (x, false))).chain(fields) {
            let mut said = vec![];
            searched(x, &mut kinds, &own, &mut said);
            bad.extend(said.into_iter().map(|m| (at, m)));
            for (n, v, own) in writes(x, &params) {
                let inner: Env = own.iter().map(|n| (n.clone(), 0)).collect();
                if flags.given.contains(&n) && !own[params.len()..].contains(&n) && flags.grade(&v, &inner) == 0 {
                    bad.push((at, format!("{n} is a yes/no value (it starts as yes or no), but a number is written to it")));
                }
            }
            *x = e.whole(x, &env, drawn);
        }
        bad.extend(e.problems.into_iter().filter(|(_, about)| about.as_ref().is_none_or(|n| defined.contains(n))).map(|(m, _)| (at, m)));
        d.yes_places = e.places;
    }
    let mut records: IndexMap<Str, Vec<Str>> = IndexMap::new();
    for d in decls.iter() {
        if let Some((Kind::Record, name, _)) = &d.group {
            records.entry(name.clone()).or_default().push(d.name().clone());
        }
    }
    let actions = actions_of(decls.iter());
    bad.extend(uneven(decls.iter(), &records, &|x| sets_of(x, &actions).some));
    bad
}

/// what each action does
pub fn actions_of<'a>(decls: impl Iterator<Item = &'a Decl>) -> HashMap<Str, Tree> {
    decls.filter(|d| d.is(Kind::Action)).filter_map(|d| Some((d.name().clone(), d.body.clone()?))).collect()
}
