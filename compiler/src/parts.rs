//! part and sequence (plugin/skills/hotplot/manual/data.md, happen.md): declarations that are written once and stand for others.
//!
//! ```text
//! part button(text, place, does)              button("Buy", (0, -3), buy)
//!     point spot = place                      part sell = button("Sell", (2, -3), sellCard)
//!         label: text                         arrow(sell.spot)
//!         click: does
//! ```
//!
//! A use is replaced by the declarations of its part, with the values given in place of the parameters. What the part defines
//! gets the name of the use in front: sell.spot is the name sellSpot. A use without a name gets one that nobody else may read.
use crate::declaration::{Decl, Field, Kind, Place, Var};
use crate::groups::{joined, joined_path};
use crate::json::Object;
use crate::python::{close_matches, head, len};
use crate::room;
use crate::syntax::{Result, colored, flat, flat_group, settle};
use crate::texts::{in_note, try_in_braces};
use crate::tree::{Held, Names, Node, Piece, Sign, Str, Tree, compare, each, given, grouped, name, names_in, num, op, set, try_over, when, with_bound, word};
use Node::*;
use indexmap::IndexMap;
use serde_json::{Value, json};
use std::collections::HashMap;

/// what a sequence has: [(name, what it is)]
pub const OF_SEQUENCE: [(&str, &str); 4] = [
    ("running", "is it on its way (yes or no)"),
    ("step", "the number of its step, 0 when it isn't running"),
    ("clock", "milliseconds since its last step"),
    ("stop", "the action that ends it"),
];
/// the time of the runs the sequences took for themselves
const LATE: &str = "sequencesLate";
/// goes on while a sequence runs. Only the ticker writes it: what the ticker does may start a sequence again
const TIME: &str = "sequencesTime";

fn refuse<T>(at: &Place, message: String) -> Result<T> {
    Err(at.mistake(message))
}

/// has it a name that others can read?
fn has_name(d: &Decl) -> bool {
    let named = matches!(d.kind, Kind::Define | Kind::Action | Kind::Use | Kind::Enum | Kind::Table | Kind::Record | Kind::Sequence);
    named && !d.nameless && d.name.is_some()
}

/// the names a tree mentions, those of its own included
fn spoken(x: &Tree) -> Names {
    let mut out: Names = names_in(x).into_iter().collect();
    each(x, |y| match &**y {
        For(_, binds) | With(_, binds) => out.extend(binds.iter().map(|(n, _)| n.clone())),
        Add(n, _) | Keep(n, _) | Row(n, _) => _ = out.insert(n.clone()),
        _ => {}
    });
    out.into_iter().map(|n| n.split_once('.').map_or(n.clone(), |(first, _)| first.into())).collect()
}

/// does a tree show by itself that it is an action?
fn does(x: &Tree) -> bool {
    match &**x {
        Set(..) | Add(..) | Keep(..) => true,
        Group(xs) => xs.iter().any(does),
        When(cases, _) => cases.iter().any(|(_, v)| does(v)),
        For(a, _) | With(a, _) => does(a),
        _ => false,
    }
}

/// a value in a message
fn told(v: &Tree) -> String {
    if let Text(s) = &**v {
        return format!("the text \"{s}\"");
    }
    if does(v) {
        return "an action".into();
    }
    let s = flat(v);
    if len(&s) < 40 { s } else { format!("{}...", head(&s, 37)) }
}

/// button(text, place = (0, 0))
fn call_of(name: &str, part: &Decl) -> String {
    let takes: Vec<String> = part.takes.iter().map(|(n, v)| v.as_ref().map_or(n.to_string(), |v| format!("{n} = {}", told(v)))).collect();
    format!("{name}({})", takes.join(", "))
}

/// [(a name, what it is called here)]
type Renamed = Vec<(Str, Str)>;

/// One use of a part: puts its values into what the part is made of
struct Fill<'a> {
    /// what is being filled, for messages
    at: Place,
    values: &'a IndexMap<Str, Tree>,
    /// a name the part defines: what it is called for this use
    names: &'a IndexMap<Str, Str>,
    /// every name the values mention
    given: &'a Names,
}

impl Fill<'_> {
    fn fail<T>(&self, message: String) -> Result<T> {
        refuse(&self.at, message)
    }

    /// what a name of the part itself is called; others stay
    fn own_name(&self, n: &Str) -> Str {
        self.names.get(n).unwrap_or(n).clone()
    }

    /// the name that stands for n, where only a name can stand
    fn plain(&self, n: &Str, own: &Renamed, what: &str) -> Result<Str> {
        if let Some(new) = given(own, n) {
            return Ok(new.clone());
        }
        let (first, rest) = n.split_once('.').map_or((&**n, None), |(a, b)| (a, Some(b)));
        let with_rest = |new: &str| rest.map_or(new.into(), |rest| format!("{new}.{rest}").into());
        if let Some(new) = given(own, first) {
            return Ok(with_rest(new));
        }
        let Some(value) = self.values.get(first) else { return Ok(with_rest(&self.own_name(&first.into()))) };
        let (mut v, mut path) = (value, vec![]);
        while let Member(of, part) = &**v {
            path.insert(0, &**part);
            v = of;
        }
        let Name(start) = &**v else { return self.fail(format!("{first} {what}, so it must be given a name, not {}", told(value))) };
        path.insert(0, start);
        Ok(with_rest(&path.join(".")))
    }

    /// names of a loop, a `with` or a function's own: one that a given value mentions, too, gets another name
    fn bind<'n>(&self, names: impl Iterator<Item = &'n Str>, own: &Renamed) -> Renamed {
        let mut out = own.clone();
        for n in names {
            let (mut new, mut k) = (n.clone(), 2);
            while self.given.contains(&new) || new != *n && self.names.contains_key(&new) {
                new = format!("{n}{k}").into();
                k += 1;
            }
            out.push((n.clone(), new));
        }
        out
    }

    /// is size(a + 1) a product here: does `size` stand for a value and not for a name?
    fn times(&self, x: &Tree, own: &Renamed) -> bool {
        let Call(n, xs, _) = &**x else { return false };
        given(own, n).is_none() && self.values.get(n).is_some_and(|v| !matches!(**v, Name(_) | Member(..)) && !xs.is_empty())
    }

    fn all(&self, xs: &[Tree], own: &Renamed) -> Result<Vec<Tree>> {
        xs.iter().map(|y| self.tree(y, own)).collect()
    }

    fn tree(&self, x: &Tree, own: &Renamed) -> Result<Tree> {
        let bare = |x: &Tree| self.times(x, own) && !x.is_held(); // size(a + 1) without brackets around it
        let new = |node| Ok(Tree::new(node));
        match &**x {
            Name(n) => {
                if let Some(new) = given(own, n) {
                    return Ok(name(new.clone()));
                }
                let Some(v) = self.values.get(n) else { return Ok(name(self.own_name(n))) };
                let Text(s) = &**v else { return Ok(v.clone()) };
                colored(s).map_or_else(
                    || self.fail(format!("{n} is the text \"{s}\" here, and a text can only stand in a label, a title, a picture or an option, not in a formula")),
                    Ok,
                )
            }
            // size(a + 1)^2 is size * (a + 1)^2, as everywhere (load.rs, products)
            Op('^', a, b, _) if bare(a) => {
                let Call(n, xs, _) = &**a else { return Ok(x.clone()) };
                let xs = self.all(xs, own)?;
                Ok(op('*', self.tree(&name(n.clone()), own)?, op('^', grouped(xs), self.tree(b, own)?)))
            }
            Op('/', _, b, _) if bare(b) || !b.is_held() && matches!(&**b, Op('^', c, ..) if bare(c)) => {
                let called = if let Op(_, c, ..) = &**b { c } else { b };
                let n = called.own_name().map_or("", |n| n);
                self.fail(format!("{n}(...) under a / can be read in two ways: write / ({n} * (...))"))
            }
            Call(n, xs, held) => {
                if self.times(x, own) {
                    let xs = self.all(xs, own)?; // a value in front of brackets: a product
                    return Ok(op('*', self.tree(&name(n.clone()), own)?, grouped(xs)));
                }
                new(Call(self.plain(n, own, "is called like a function")?, self.all(xs, own)?, *held))
            }
            Slope(n, xs) => new(Slope(self.plain(n, own, "is used as a function")?, self.all(xs, own)?)),
            Set(n, v) => new(Set(self.plain(n, own, "is written with -> in this part")?, self.tree(v, own)?)),
            Row(n, row) => new(Row(self.plain(n, own, "is used as a table")?, row.clone())),
            Keep(n, c) => new(Keep(self.plain(n, own, "is used as a record")?, self.tree(c, own)?)),
            Add(n, given) => {
                let n = self.plain(n, own, "is used as a record")?;
                new(Add(n, given.iter().map(|(p, v)| Ok((p.clone(), self.tree(v, own)?))).collect::<Result<_>>()?))
            }
            Latex(pieces) => {
                let filled = pieces.iter().map(|p| {
                    let Piece::Name(n) = p else { return Ok(p.clone()) };
                    let Name(n) = &**n else { return Ok(p.clone()) };
                    Ok(Piece::Name(name(self.plain(n, own, "stands inside latex \"...\"")?)))
                });
                new(Latex(filled.collect::<Result<_>>()?))
            }
            For(a, binds) | With(a, binds) => {
                let inner = self.bind(binds.iter().map(|(n, _)| n), own);
                let a = self.tree(a, &inner)?;
                let binds = binds.iter().map(|(n, v)| Ok((given(&inner, n).unwrap_or(n).clone(), self.tree(v, own)?))).collect::<Result<_>>()?;
                Ok(crate::syntax::bind(matches!(**x, For(..)), a, binds))
            }
            Group(xs) => {
                let xs = self.all(xs, own)?;
                Ok(if xs.iter().any(does) { flat_group(xs) } else { Tree::new(Group(xs)) }) // several actions given as one: they are part of these
            }
            _ => try_over(x, &mut |y| self.tree(y, own)),
        }
    }

    /// `${name}` in a label or a title: a text goes in as it is, a name stays a name
    fn text(&self, s: &str) -> Result<Str> {
        let new = try_in_braces(s, false, &mut |n| match self.values.get(n) {
            None => Ok(Some(format!("${{{}}}", self.own_name(&n.into())))),
            Some(v) => self.said(n, v).map(Some),
        });
        new.map(Str::from)
    }

    /// a value in a text
    fn said(&self, n: &str, v: &Tree) -> Result<String> {
        match &**v {
            Text(s) => return Ok(s.to_string()),
            Num(_) => return Ok(flat(v)),
            Neg(a) if matches!(**a, Num(_)) => return Ok(flat(v)),
            Name(n) => return Ok(format!("${{{n}}}")),
            Member(_, last) if !matches!(&**last, "x" | "y" | "length" | "total") => {
                let path = flat(v);
                let is_word = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_');
                if path.split('.').all(is_word) {
                    return Ok(format!("${{{}}}", joined_path(&path)));
                }
            }
            _ => {}
        }
        self.fail(format!("a label can only show a name, and {n} is {} here: name it in the part (num shown = {n}) and write ${{shown}}", told(v)))
    }

    fn note(&self, s: &str) -> Str {
        let new = in_note(s, &mut |all, n| Some(match self.values.get(n) {
            None => all.replace(n, &self.own_name(&n.into())),
            Some(v) => match &**v {
                Text(s) => s.to_string(),
                Name(new) => all.replace(n, new),
                _ => all.replace(n, &flat(v)),
            },
        }));
        new.into()
    }

    fn field(&self, option: &str, v: &Field) -> Result<Field> {
        Ok(match v {
            Field::Text(s) => Field::Text(self.text(s)?),
            Field::Json(v) => Field::Json(self.json(v)?),
            Field::Tree(x) => {
                if let Name(n) = &**x
                    && let Some(given) = self.values.get(n)
                {
                    match &**given {
                        Text(s) => return Ok(Field::Text(s.clone())), // label: text   show: visible
                        _ if matches!(option, "label" | "picture") => return Ok(Field::Text(self.said(n, given)?.into())),
                        Word(w @ ("yes" | "no")) => return Ok(Field::yes(*w == "yes")),
                        _ => {}
                    }
                }
                Field::Tree(self.tree(x, &vec![])?)
            }
        })
    }

    fn json(&self, v: &Value) -> Result<Value> {
        Ok(match v {
            Value::Object(o) => Value::Object(o.iter().map(|(k, v)| Ok((k.clone(), self.json(v)?))).collect::<Result<_>>()?),
            Value::Array(xs) => Value::Array(xs.iter().map(|v| self.json(v)).collect::<Result<_>>()?),
            Value::String(s) => {
                let mut plain = |n: &str| Ok(Some(format!("${{{}}}", self.plain(&n.into(), &vec![], "stands inside json \"...\"")?)));
                try_in_braces(s, false, &mut plain)?.into()
            }
            v => v.clone(),
        })
    }

    /// a declaration of the part as it stands for this use
    fn declaration(&mut self, d: &Decl) -> Result<Decl> {
        let at = Place { used: self.at.used.clone(), ..d.at.clone() };
        self.at = at.clone();
        let (mut out, mut own, none) = (d.clone(), vec![], vec![]);
        if let Some(params) = &d.params {
            own = self.bind(params.iter(), &none);
            out.params = Some(params.iter().map(|p| given(&own, p).unwrap_or(p).clone()).collect());
        }
        if d.is(Kind::Note) {
            out.text = self.note(&d.text);
        } else if let Some(n) = &d.name {
            out.name = Some(if matches!(d.kind, Kind::Draw | Kind::Image | Kind::Folder) || d.nameless { self.text(n)? } else { self.own_name(n) });
        }
        let maybe = |x: &Option<Tree>, own: &Renamed| x.as_ref().map(|x| self.tree(x, own)).transpose();
        out.body = maybe(&d.body, &own)?;
        out.slider = self.all(&d.slider, &none)?;
        out.cond = maybe(&d.cond, &none)?;
        out.args = d.args.iter().map(|(n, x)| Ok((n.clone(), self.given_on(x)?))).collect::<Result<_>>()?;
        out.steps = d.steps.iter().map(|(wait, does)| Ok((maybe(wait, &none)?, maybe(does, &none)?))).collect::<Result<_>>()?;
        out.repeat = maybe(&d.repeat, &none)?;
        out.fields = d.fields.iter().map(|(n, v)| Ok((n.clone(), self.field(n, v)?))).collect::<Result<_>>()?;
        if d.kind.is_group() {
            for y in &mut out.items {
                y.body = maybe(&y.body, &none)?;
            }
        } else {
            out.items = d.items.iter().map(|y| self.declaration(y)).collect::<Result<_>>()?;
        }
        if d.later {
            settle(&mut out).or_else(|message| refuse(&at, message.into()))?;
        }
        Ok(out)
    }

    /// a value handed on to another part
    fn given_on(&self, x: &Tree) -> Result<Tree> {
        match &**x {
            Text(s) => Ok(Tree::new(Text(self.text(s)?))),
            Name(n) if let Some(v) = self.values.get(n) => Ok(v.clone()),
            _ => self.tree(x, &vec![]),
        }
    }
}

/// The parts of a source, and what became of their uses
#[derive(Default)]
pub struct Parts {
    pub parts: IndexMap<Str, Decl>,
    pub uses: HashMap<Str, usize>,
    /// what is in a use with a name: {sell: {spot: sellSpot}}
    pub holds: IndexMap<Str, IndexMap<Str, Str>>,
    /// the uses with a name, as they are written
    pub named: Vec<Decl>,
    pub sequences: Vec<Decl>,
    /// [(file, line)] of the loops written with `in`
    pub loops: Vec<(Str, usize)>,
    /// [(file, line, word)] of the types as they were called before
    pub words: Vec<(Str, usize, Str)>,
    /// the uses with a name, those inside of parts too
    every_use: Vec<Decl>,
    /// a name of a use without a name: (its part, the part's own name)
    private: HashMap<Str, (Str, Str)>,
    /// the number of the last use without a name
    count: HashMap<Str, usize>,
    taken: Names,
    /// all names that are read somewhere
    mentioned: Names,
}

/// every declaration, with those in folders and `when` blocks
pub fn all_of(items: &[Decl]) -> Vec<&Decl> {
    fn walk<'a>(items: &'a [Decl], out: &mut Vec<&'a Decl>) {
        for d in items {
            out.push(d);
            if d.kind.holds_others() {
                walk(&d.items, out);
            }
        }
    }
    let mut out = vec![];
    walk(items, &mut out);
    out
}

impl Parts {
    fn new(items: &[Decl]) -> Result<Self> {
        let mut out = Parts::default();
        let all = all_of(items);
        let name_of = |d: &Decl| d.name.clone().filter(|_| has_name(d) || d.nameless);
        for d in &all {
            if d.is(Kind::Part) {
                if let Some(other) = out.parts.get(d.name()) {
                    return refuse(&d.at, format!("the part {} is written twice (also {})", d.name(), other.at));
                }
                out.parts.insert(d.name().clone(), (*d).clone());
            }
            out.taken.extend(name_of(d));
        }
        for d in all {
            if let Some(part) = name_of(d).and_then(|n| out.parts.get(&n)) {
                return refuse(&d.at, format!("{} is the name of a part ({}): choose another one", d.name(), part.at));
            }
        }
        Ok(out)
    }

    /// button(1, 2) and ok = button(1, 2) could be calls of a function: with a part of that name they are uses
    fn as_use(&self, d: Decl) -> Result<Decl> {
        if d.is(Kind::Use) {
            if self.parts.contains_key(&d.of) {
                return Ok(d);
            }
            let near = close_matches(&d.of, self.parts.keys(), 1, 0.6);
            let hint = near.first().map_or_else(|| format!(": write `part {}(...)` with its lines under it", d.of), |near| format!(" (did you mean {near}?)"));
            return refuse(&d.at, format!("there is no part called {}{hint}", d.of));
        }
        let Some(Call(of, xs, _)) = d.body.as_deref() else { return Ok(d) };
        if !matches!(d.kind, Kind::Draw | Kind::Define | Kind::Action) || !self.parts.contains_key(of) {
            return Ok(d);
        }
        if d.is(Kind::Draw) && d.name.is_some() {
            return refuse(&d.at, format!("{of} is a part, not something to show: write `{of}(...)`, or `part name = {of}(...)`"));
        }
        if d.has_params() || d.var != Var::No {
            return refuse(&d.at, format!("{of} is a part, not a value: write `part {} = {of}(...)`", d.name()));
        }
        if !d.fields.is_empty() || !d.slider.is_empty() || d.shown {
            return refuse(&d.at, format!("nothing can stand under a use of a part: give {of} a parameter for it"));
        }
        let args = xs.iter().map(|y| (None, y.clone())).collect();
        Ok(Decl { kind: Kind::Use, of: of.clone(), args, body: None, ..d })
    }

    /// {parameter: value} of a use
    fn values(d: &Decl, part: &Decl) -> Result<IndexMap<Str, Tree>> {
        let like = call_of(&d.of, part);
        let names: Vec<&Str> = part.takes.iter().map(|(n, _)| n).collect();
        let (mut out, mut by_name) = (IndexMap::new(), false);
        for (k, (n, v)) in d.args.iter().enumerate() {
            by_name |= n.is_some();
            let n = match n {
                None if by_name => return refuse(&d.at, format!("after a value with a name, every value needs its name: {like}")),
                None if k >= names.len() => return refuse(&d.at, format!("too many values: {like}")),
                None => names[k],
                Some(n) if !names.contains(&n) => {
                    let near = close_matches(n, &names, 1, 0.5);
                    let hint = near.first().map_or_else(|| format!(": {like}"), |near| format!(" (did you mean {near}?)"));
                    return refuse(&d.at, format!("the part {} has no {n}{hint}", d.of));
                }
                Some(n) => n,
            };
            if out.insert(n.clone(), v.clone()).is_some() {
                return refuse(&d.at, format!("{n} is given twice"));
            }
        }
        let missing: Vec<&str> = part.takes.iter().filter(|(n, v)| v.is_none() && !out.contains_key(n)).map(|(n, _)| &**n).collect();
        if !missing.is_empty() {
            return refuse(&d.at, format!("{} {} missing: {like}", missing.join(" and "), if missing.len() == 1 { "is" } else { "are" }));
        }
        for (n, v) in &part.takes {
            // what isn't given; it may use the ones before it
            if let (Some(v), false) = (v, out.contains_key(n)) {
                let v = Fill { at: part.at.clone(), values: &out, names: &IndexMap::new(), given: &Names::new() }.given_on(v)?;
                out.insert(n.clone(), v);
            }
        }
        Ok(out)
    }

    /// a list of declarations without uses; inside: the parts this stands in; held: the `when` or folder around it
    fn expand(&mut self, items: Vec<Decl>, inside: &[Str], held: Option<Kind>) -> Result<Vec<Decl>> {
        let Some(_room) = room::enter() else { return Ok(vec![]) };
        let mut out = vec![];
        for d in items {
            if d.is(Kind::Part) {
                if !inside.is_empty() {
                    return refuse(&d.at, "a part can't be written inside a part: write it beside it, and use it here".into());
                }
                if held == Some(Kind::When) {
                    return refuse(&d.at, "a part can't be written inside a when: write it outside, and use it here".into());
                }
                continue;
            }
            let mut d = self.as_use(d)?;
            if d.is(Kind::Use) {
                out.extend(self.put_use(d, inside, held)?);
                continue;
            }
            if d.kind.holds_others() {
                d.items = self.expand(d.items, inside, Some(d.kind))?;
            }
            out.push(d);
        }
        Ok(out)
    }

    fn put_use(&mut self, d: Decl, inside: &[Str], held: Option<Kind>) -> Result<Vec<Decl>> {
        let part = self.parts[&d.of].clone();
        if let Some(word) = d.type_word.as_ref().filter(|w| &***w != "part") {
            return refuse(&d.at, format!("{} is a part, not a {word}: write `part {} = {}(...)`", d.name(), d.name(), d.of));
        }
        if let Some(at) = inside.iter().position(|n| *n == d.of) {
            return refuse(&d.at, format!("a part can't use itself: {} -> {}", inside[at..].join(" -> "), d.of));
        }
        *self.uses.entry(d.of.clone()).or_insert(0) += 1;
        let values = Self::values(&d, &part)?;
        let mut seen: IndexMap<Str, &Decl> = IndexMap::new();
        for y in all_of(&part.items).into_iter().filter(|y| has_name(y)) {
            let n = y.name();
            if values.contains_key(n) {
                return refuse(&y.at, format!("{n} is a parameter of the part {}, so the part can't define it, too", part.name()));
            }
            if let Some(other) = seen.insert(n.clone(), y) {
                return refuse(&y.at, format!("{n} is defined twice in the part {} (also {})", part.name(), other.at));
            }
        }
        let call = d.name.clone().unwrap_or_else(|| {
            let mut k = self.count.get(&d.of).copied().unwrap_or(0);
            loop {
                k += 1;
                let call: Str = format!("{}{k}", d.of).into();
                if !self.taken.contains(&call) && !seen.keys().any(|n| self.taken.contains(&joined(&call, n))) {
                    self.count.insert(d.of.clone(), k);
                    return call;
                }
            }
        });
        let names: IndexMap<Str, Str> = seen.keys().map(|n| (n.clone(), joined(&call, n))).collect();
        if d.name.is_none() {
            self.private.extend(names.iter().map(|(n, new)| (new.clone(), (d.of.clone(), n.clone()))));
        } else {
            if self.holds.contains_key(&call) {
                return refuse(&d.at, format!("{call} is defined twice"));
            }
            self.holds.insert(call, names.clone());
            self.every_use.push(d.clone());
            if d.at.used.is_none() {
                self.named.push(d.clone());
            }
        }
        let given = values.values().flat_map(spoken).collect();
        let used: Str = d.at.to_string().into();
        let mut out = vec![];
        for y in &part.items {
            if let (Kind::Folder, Some(held)) = (y.kind, held) {
                let place = if held == Kind::When { "a when" } else { "folders" };
                return refuse(&d.at, format!("the part {} holds a folder, and folders can't stand in {place}: use it outside of one", d.of));
            }
            let at = Place { used: Some(used.clone()), ..y.at.clone() };
            let z = Fill { at, values: &values, names: &names, given: &given }.declaration(y)?;
            if held == Some(Kind::When) && z.is(Kind::Draw) && matches!(z.body.as_deref(), Some(Compare(..))) {
                return refuse(&d.at, format!("the part {} draws an equation or inequality, which can't stand in a when", d.of));
            }
            out.push(marked(z, &used, &names));
        }
        self.expand(out, &[inside, std::slice::from_ref(&d.of)].concat(), held)
    }

    /// what is written and never used: it wasn't checked, or never runs
    pub fn notes(&self) -> Vec<String> {
        let unused = self.parts.iter().filter(|(n, _)| !self.uses.contains_key(*n));
        let mut out: Vec<String> = unused.map(|(n, d)| format!("{}: the part {n} is never used, so what is in it wasn't checked", d.at)).collect();
        for d in self.sequences.iter().filter(|d| !self.mentioned.contains(d.name())) {
            let own = d.own_name();
            out.push(format!("{}: nothing starts the sequence {own}: write {own} in an action or a click", d.at));
        }
        out
    }

    /// for the editor: what the parts, uses and sequences of a file are
    pub fn cards(&self, file: &str) -> Object {
        let mut out = Object::new();
        let mut add = |d: &Decl, kind: &str, text: String, more: Value| {
            let mut card = json!({"kind": kind, "line": d.at.line, "text": text});
            if let (Value::Object(card), Value::Object(more)) = (&mut card, more) {
                card.extend(more);
            }
            out.insert(d.name().to_string(), card);
        };
        for (n, d) in self.parts.iter().filter(|(_, d)| *d.at.file == *file) {
            let holds: Vec<&str> = all_of(&d.items).into_iter().filter(|y| has_name(y)).map(|y| &**y.name()).collect();
            add(d, "part", format!("part {}", call_of(n, d)), json!({"used": self.uses.get(n).copied().unwrap_or(0), "holds": holds}));
        }
        for d in self.named.iter().filter(|d| *d.at.file == *file) {
            let holds: Vec<&str> = self.holds[d.name()].keys().map(|n| &**n).collect();
            add(d, "use", format!("part {} = {}(...)", d.name(), d.of), json!({"of": &*d.of, "holds": holds}));
        }
        for d in self.sequences.iter().filter(|d| *d.at.file == *file) {
            let holds: Vec<&str> = OF_SEQUENCE.iter().map(|(n, _)| *n).collect();
            let about: Object = OF_SEQUENCE.iter().map(|(n, s)| (n.to_string(), format!("{}{}.", s[..1].to_uppercase(), &s[1..]).into())).collect();
            add(d, "sequence", format!("sequence {}", d.name()), json!({"holds": holds, "about": about}));
        }
        out
    }
}

/// for messages: where it is used, and what the part itself calls it
fn marked(mut z: Decl, used: &Str, names: &IndexMap<Str, Str>) -> Decl {
    z.at.used = Some(z.at.used.map_or(used.clone(), |before| format!("{before}, {used}").into()));
    if has_name(&z) {
        let own = names.iter().find(|(_, new)| *new == z.name()).map_or(z.name(), |(own, _)| own);
        z.own = Some(own.clone());
    }
    if z.kind.holds_others() {
        z.items = z.items.into_iter().map(|y| marked(y, used, names)).collect();
    }
    z
}

/// a definition of the sequence d: d.running
fn member(d: &Decl, n: &str, body: Tree) -> Decl {
    let mut out = Decl::new(Kind::Define, &d.at.file, d.at.line);
    out.at = d.at.clone();
    out.name = Some(joined(d.name(), n));
    out.body = Some(body);
    out.made = true;
    out
}

/// the definitions of a sequence: payCards starts it; its Step, Began, Due and Next do the rest (see `with_ticker`)
fn played(d: &Decl) -> Result<Vec<Decl>> {
    let me = d.name().clone();
    let mut steps = d.steps.clone();
    let asks = d.repeat.as_ref().filter(|r| !matches!(***r, Word("yes" | "no")));
    if asks.is_some() && steps.last().is_some_and(|(_, does)| does.is_some()) {
        steps.push((None, None)); // the condition is asked in a run of its own: it has to see what the last step wrote
    }
    let own = |n: &str| joined(&me, n);
    let (step, clock, began, time) = (name(own("step")), name(own("clock")), name(own("began")), name(TIME));
    for y in steps.iter().filter_map(|(_, does)| does.as_ref()).flat_map(runs_itself) {
        if *y == *me || *y == *own("stop") || y == format!("{me}.stop") {
            let what = if *y == *me { "starts" } else { "stops" };
            return refuse(&d.at, format!("{me} {what} itself: write `repeat: yes` or `repeat: some condition` under it instead"));
        }
    }
    let (zero, one) = (num("0"), num("1"));
    let nth = |n: usize| compare(step.clone(), Sign::Equal, num(&n.to_string()));
    let to_step = |v: Tree| set(own("step"), v);
    let start = Tree::new(Group(vec![to_step(one.clone()), set(own("began"), time.clone())]));
    let mut out = vec![Decl { kind: Kind::Action, name: Some(me.clone()), own: d.own.clone(), made: false, ..member(d, "", start) }];
    out.push(Decl { var: Var::Yes, ..member(d, "step", zero.clone()) });
    out.push(Decl { var: Var::Yes, ..member(d, "began", zero.clone()) });
    out.push(member(d, "clock", op('-', time, began.clone())));
    out.push(member(d, "running", compare(step.clone(), Sign::More, zero.clone())));
    out.push(Decl { kind: Kind::Action, ..member(d, "stop", to_step(zero.clone())) });
    let mut waits: Vec<Tree> = steps.iter().map(|(wait, _)| wait.clone().unwrap_or(zero.clone())).collect();
    let wait = if waits.len() == 1 { waits.remove(0) } else { Tree::new(When(waits.into_iter().enumerate().map(|(n, w)| (nth(n + 1), w)).collect(), None)) };
    out.push(member(d, "wait", wait));
    let due = vec![compare(step.clone(), Sign::More, zero.clone()), compare(clock, Sign::AtLeast, name(own("wait")))];
    out.push(member(d, "due", Tree::new(And(due))));
    let many = steps.len();
    let mut cases: Vec<(Tree, Tree)> = steps.into_iter().enumerate().map(|(n, (_, does))| {
        let after = match d.repeat.as_ref() {
            _ if n + 1 < many => num(&(n + 2).to_string()),
            None => zero.clone(),
            Some(r) => match **r {
                Word("no") => zero.clone(),
                Word("yes") => one.clone(),
                _ => when(r.clone(), one.clone(), Some(zero.clone())),
            },
        };
        (nth(n + 1), flat_group(does.into_iter().chain([to_step(after)]).collect()))
    }).collect();
    let next = if many == 1 { cases.remove(0).1 } else { Tree::new(When(cases, None)) };
    let next = flat_group(vec![next, set(own("began"), op('+', began, name(own("wait"))))]);
    out.push(Decl { kind: Kind::Action, sequence: Some(format!("the sequence {}", d.own_name()).into()), ..member(d, "next", next) });
    Ok(out)
}

/// the names an action runs, itself (not what those run)
fn runs_itself(b: &Tree) -> Vec<String> {
    let all = |xs: &mut dyn Iterator<Item = &Tree>| xs.flat_map(runs_itself).collect();
    match &**b {
        Name(n) | Call(n, ..) => vec![n.to_string()],
        Member(..) => vec![flat(b)],
        When(cases, other) => all(&mut cases.iter().map(|(_, v)| v).chain(other)),
        Group(xs) => all(&mut xs.iter()),
        With(a, _) | For(a, _) => runs_itself(a),
        _ => vec![],
    }
}

/// x with the time of the sequences' own runs added to each `dt`
fn longer(x: &Tree, both: &Tree) -> Tree {
    if matches!(**x, Word("dt")) { both.clone() } else { crate::tree::over(x, &mut |y| longer(y, both)) }
}

fn ticker_in(items: &mut [Decl]) -> Option<&mut Decl> {
    items.iter_mut().find_map(|d| match d.kind {
        Kind::Every => Some(d),
        kind if kind.holds_others() => ticker_in(&mut d.items),
        _ => None,
    })
}

/// The ticker that plays them. A step that is due has a run of the ticker for itself, so it can never write what something
/// else writes at that moment; the time of that run is added to the next one
fn with_ticker(items: &mut Vec<Decl>, sequences: &[Decl]) {
    let zero = num("0");
    let both = op('+', word("dt"), name(LATE));
    let of = |s: &Decl, n: &str| name(joined(s.name(), n));
    let mut going: Vec<Tree> = sequences.iter().map(|s| compare(of(s, "step"), Sign::More, zero.clone())).collect();
    let going = if going.len() == 1 { going.remove(0) } else { Tree::new(Or(going)) };
    let goes_on = when(going, set(TIME, op('+', name(TIME), both.clone())), None);
    let due = sequences.iter().map(|s| (of(s, "due"), Tree::new(Group(vec![of(s, "next"), set(LATE, both.clone())])))).collect();
    let made = |body: Tree, var| {
        let first = &sequences[0].at;
        Decl { body: Some(body), var, made: true, ..Decl::new(Kind::Define, &first.file, first.line) }
    };
    let old = ticker_in(items);
    let usual = old.iter().filter_map(|d| d.body.as_ref()).map(|x| longer(x, &both)).chain([goes_on, set(LATE, zero.clone())]);
    let body = Tree::new(When(due, Some(flat_group(usual.collect()))));
    match old {
        Some(d) => d.body = Some(body),
        None => items.push(Decl { kind: Kind::Every, ..made(body, Var::No) }),
    }
    items.extend([TIME, LATE].map(|n| Decl { name: Some(n.into()), ..made(zero.clone(), Var::Yes) }));
}

/// sell.spot -> sellSpot, for the uses of parts and for sequences (enum, table and record: groups.rs)
struct Dots<'a> {
    holds: &'a IndexMap<Str, IndexMap<Str, Str>>,
    /// the uses of parts: what part it is
    kinds: HashMap<Str, Str>,
}

impl Dots<'_> {
    fn name(&self, at: &Place, group: &str, n: &str) -> Result<Str> {
        let holds = &self.holds[group];
        if let Some(new) = holds.get(n) {
            return Ok(new.clone());
        }
        let hint = match close_matches(n, holds.keys(), 1, 0.6).first() {
            Some(near) => format!(" (did you mean {near}?)"),
            None if holds.is_empty() => ": it has nothing with a name".into(),
            None => format!(": it has {}", holds.keys().take(8).map(|n| &**n).collect::<Vec<_>>().join(", ")),
        };
        refuse(at, format!("{group} has no {n}{hint}"))
    }

    /// sell.spot, dialog.ok.spot, held.price: as far as it leads into a part
    fn path(&self, at: &Place, s: &Str, own: &[Str]) -> Result<Str> {
        let mut parts = s.split('.');
        let mut first = Str::from(parts.next().unwrap_or(""));
        while self.holds.contains_key(&first)
            && !own.contains(&first)
            && let Some(n) = parts.next()
        {
            first = self.name(at, &first, n)?;
        }
        Ok(parts.fold(first, |path, n| format!("{path}.{n}").into()))
    }

    fn go(&self, at: &Place, x: &Tree, own: &[Str]) -> Result<Tree> {
        let go = |y: &Tree| self.go(at, y, own);
        let bound = |binds: &[(Str, Tree)]| binds.iter().map(|(n, v)| Ok((n.clone(), go(v)?))).collect::<Result<_>>();
        Ok(Tree::new(match &**x {
            Member(a, part) => {
                let a = go(a)?;
                match &*a {
                    Name(group) if self.holds.contains_key(group) && !own.contains(group) => return Ok(name(self.name(at, group, part)?)),
                    _ => Member(a, part.clone()),
                }
            }
            Dot(a, part, xs) => {
                let (a, xs) = (go(a)?, xs.iter().map(go).collect::<Result<_>>()?);
                match &*a {
                    Name(group) if self.holds.contains_key(group) && !own.contains(group) => Call(self.name(at, group, part)?, xs, Held(false)), // sell.score(3), a function of the part
                    _ => Dot(a, part.clone(), xs),
                }
            }
            Call(n, xs, _) if n.contains('.') => {
                let new = self.path(at, n, own)?;
                if new.contains('.') {
                    return refuse(at, format!("nothing is called {n}"));
                }
                Call(new, xs.iter().map(go).collect::<Result<_>>()?, Held(false))
            }
            Set(n, v) if n.contains('.') => Set(self.path(at, n, own)?, go(v)?),
            Keep(n, c) if n.contains('.') => Keep(self.path(at, n, own)?, go(c)?),
            Add(n, given) if n.contains('.') => Add(self.path(at, n, own)?, bound(given)?),
            For(a, binds) | With(a, binds) => {
                let a = self.go(at, a, &with_bound(own, binds))?;
                return Ok(crate::syntax::bind(matches!(**x, For(..)), a, bound(binds)?));
            }
            _ => return try_over(x, &mut |y| self.go(at, y, own)),
        }))
    }

    /// sell alone is no value
    fn bare(&self, at: &Place, x: &Tree, own: &[Str]) -> Result<()> {
        if !names_in(x).iter().any(|n| self.kinds.contains_key(n)) {
            return Ok(());
        }
        if let Name(n) | Call(n, ..) | Set(n, _) = &**x
            && let Some(of) = self.kinds.get(n).filter(|_| !own.contains(n))
        {
            let hint = self.holds[n].keys().next().map_or(String::new(), |first| format!(": write what of it, like {n}.{first}"));
            return refuse(at, format!("{n} is a use of {of}, not a value{hint}"));
        }
        let more = if let For(_, binds) | With(_, binds) = &**x { with_bound(own, binds) } else { own.to_vec() };
        x.children().into_iter().try_for_each(|y| self.bare(at, y, &more))
    }

    fn all(&self, items: &mut [Decl]) -> Result<()> {
        for d in items {
            let (at, own) = (d.at.clone(), d.params().to_vec());
            for x in d.formulas_mut() {
                *x = self.go(&at, x, &own)?;
                self.bare(&at, x, &own)?;
            }
            if d.kind.holds_others() {
                self.all(&mut d.items)?;
            }
        }
        Ok(())
    }
}

/// what stands in a declaration that may mention names of others
fn trees_of(d: &Decl) -> Vec<&Tree> {
    let mut out: Vec<&Tree> = d.body.iter().chain(d.fields.values().filter_map(Field::tree)).collect();
    out.extend(d.args.iter().map(|(_, v)| v));
    out.extend(d.steps.iter().flat_map(|(wait, does)| wait.iter().chain(does)));
    out.extend(&d.cond);
    out
}

/// the declarations of a whole source without parts, uses and sequences
pub fn put_in_place(items: Vec<Decl>) -> Result<(Vec<Decl>, Parts)> {
    let mut parts = Parts::new(&items)?;
    for y in parts.parts.values().flat_map(|part| all_of(&part.items)) {
        let message = match y.kind {
            Kind::Every => "the ticker can't stand in a part: write an action in it, and run that in the ticker",
            Kind::Include => "include can't stand in a part",
            Kind::Raw => "raw can't stand in a part",
            _ => continue,
        };
        return refuse(&y.at, message.into());
    }
    let outside = if parts.parts.is_empty() { vec![] } else { items.clone() };
    let items = parts.expand(items, &[], None)?;
    for d in all_of(&outside) {
        for n in trees_of(d).into_iter().flat_map(names_in) {
            if let Some((of, own)) = parts.private.get(&n) {
                return refuse(&d.at, format!("{n} belongs to a use of the part {of} without a name: write `part name = {of}(...)` there, and `name.{own}` here"));
            }
        }
    }
    let mut items = play(items, &mut parts.sequences)?;
    if !parts.sequences.is_empty() {
        parts.mentioned = all_of(&items).into_iter().flat_map(trees_of).flat_map(names_in).collect();
        with_ticker(&mut items, &parts.sequences);
        for s in &parts.sequences {
            parts.holds.insert(s.name().clone(), OF_SEQUENCE.iter().map(|(n, _)| (Str::from(*n), joined(s.name(), n))).collect());
        }
    }
    if !parts.every_use.is_empty() {
        let has_value = |d: &&Decl| has_name(d) && matches!(d.kind, Kind::Define | Kind::Action | Kind::Enum | Kind::Table | Kind::Record);
        let defined: HashMap<&Str, &Decl> = all_of(&items).into_iter().filter(has_value).map(|d| (d.name(), d)).collect();
        for d in &parts.every_use {
            if let Some(other) = defined.get(d.name()) {
                return refuse(&d.at, format!("{} is defined twice (also {})", d.name(), other.at));
            }
        }
    }
    if !parts.holds.is_empty() {
        let kinds = parts.every_use.iter().map(|d| (d.name().clone(), format!("the part {}", d.of).into())).collect();
        Dots { holds: &parts.holds, kinds }.all(&mut items)?;
    }
    Ok((items, parts))
}

/// with what each sequence stands for in its place
fn play(items: Vec<Decl>, sequences: &mut Vec<Decl>) -> Result<Vec<Decl>> {
    let mut out = vec![];
    for mut d in items {
        if d.is(Kind::Sequence) {
            out.extend(played(&d)?);
            sequences.push(d);
            continue;
        }
        if d.kind.holds_others() {
            d.items = play(d.items, sequences)?;
        }
        out.push(d);
    }
    Ok(out)
}
