//! A formula as functions for the graphics card, one for each function of the graph (flat.rs writes all of them as one row of steps instead). For what
//! that can't do: points in space, and functions in functions in functions, as `f(f(f(f(f(z)))))` for a fractal: five times the same in a row
//! is a loop here, so that the program stays small however often it is gone through.
use crate::code::{Bin, Code, Fold, Id, Node, Un};
use crate::graph::Graph;
use crate::parse::{Big, Cmp};
use crate::value::{Thing, Ty, Val};
use std::collections::HashMap;
use std::fmt::Write;
use std::rc::Rc;

/// a list longer than this isn't handed from one function to the next
const LONGEST_ROW: usize = 64;
/// ... and so many lines are written at the most
const LONGEST: usize = 300_000;

/// how many numbers a value is made of, and how many values there are if it is a list
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Kind {
    wide: usize,
    row: Option<usize>,
}
const ONE: Kind = Kind { wide: 1, row: None };
impl Kind {
    fn text(self) -> String {
        let one = ["f32", "vec2f", "vec3f"][self.wide - 1];
        self.row.map_or(one.to_string(), |n| format!("array<{one}, {n}>"))
    }
}
#[derive(Clone, Debug)]
struct Got {
    text: String,
    kind: Kind,
    /// a list among the numbers: where it begins
    table: Option<usize>,
}
/// the function that is being written
struct Body {
    code: Rc<Code>,
    moves: Vec<bool>,
    slots: Vec<Option<Got>>,
    /// the element that a list is at
    at: Option<String>,
    lines: String,
    memo: HashMap<Id, Got>,
    /// what is worked out already, by its text
    same: HashMap<String, Got>,
    names: usize,
}
struct Speller<'a> {
    g: &'a mut Graph,
    numbers: Vec<f32>,
    functions: String,
    done: HashMap<(u32, Vec<Kind>), (String, Kind)>,
    /// numbers that are read once for each pixel
    once: HashMap<u32, String>,
    head: String,
    setup: String,
}
type R<T> = Option<T>;

/// The functions `codes` of three numbers as one, `colour`, which gives all three of theirs. `numbers`: what it reads is put behind them.
pub fn three(g: &mut Graph, codes: [u32; 3], numbers: &mut Vec<f32>) -> Option<String> {
    let mut s = Speller { g, numbers: std::mem::take(numbers), functions: String::new(), done: HashMap::new(), once: HashMap::new(), head: String::new(), setup: String::new() };
    let args: Vec<Got> = (0..3).map(|k| Got { text: format!("x{k}"), kind: ONE, table: None }).collect();
    let (mut lines, mut same, mut names, mut outs) = (String::new(), HashMap::new(), 0, vec![]);
    for c in codes {
        let code = s.g.codes[c as usize].clone();
        let mut b = Body::new(code.clone(), args.clone())?;
        (b.lines, b.same, b.names) = (lines, same, names);
        let y = s.value(&mut b, code.root)?;
        if y.kind != ONE { return None }
        outs.push(y.text);
        (lines, same, names) = (b.lines, b.same, b.names);
    }
    *numbers = s.numbers;
    Some(format!("{}{}fn colour(x0: f32, x1: f32, x2: f32) -> vec3f {{\n{}{lines}return vec3f({});\n}}\n", s.head, s.functions, s.setup, outs.join(", ")))
}

fn wide_of(ty: Ty) -> R<usize> {
    Some(match ty.element() { Ty::Num => 1, Ty::Point | Ty::Thing(Thing::Complex) => 2, Ty::Thing(Thing::Space) => 3, _ => return None })
}
fn parts_of(v: &Val, wide: usize) -> Vec<f64> {
    match v {
        Val::Num(n) => std::iter::once(n.v()).chain([0.0; 2]).take(wide).collect(),
        Val::Point(p) => vec![p[0].v(), p[1].v()],
        v if wide == 3 => v.space().iter().map(|n| n.v()).collect(),
        v => { let z = crate::complex::of(v); vec![z.0, z.1] }
    }
}
fn literal(x: f64) -> String {
    let y = x as f32;
    if y.is_nan() { "nan()".into() } else if y.is_infinite() { if y > 0.0 { "area.odd.y".into() } else { "-area.odd.y".into() } } else { format!("f32({y:?})") }
}
/// the node behind one that only remembers
fn plain(code: &Code, mut id: Id) -> Id {
    while let Node::Lazy(_, x) = code.nodes[id as usize] { id = x }
    id
}
fn alike(code: &Code, a: Id, b: Id) -> bool {
    let (a, b) = (plain(code, a), plain(code, b));
    a == b || match (&code.nodes[a as usize], &code.nodes[b as usize]) {
        (Node::Slot(p), Node::Slot(q)) | (Node::Global(p), Node::Global(q)) => p == q,
        (Node::Num(p), Node::Num(q)) => p == q,
        (Node::Extra(p, v), Node::Extra(q, w)) => p == q && v.len() == w.len() && v.iter().zip(w.iter()).all(|(a, b)| alike(code, *a, *b)),
        (Node::MakePoint(p, q), Node::MakePoint(r, s)) => alike(code, *p, *r) && alike(code, *q, *s),
        _ => false,
    }
}

impl Body {
    fn new(code: Rc<Code>, args: Vec<Got>) -> R<Body> {
        let moves = crate::flat::moving(&code, &vec![true; args.len()], true, true);
        let mut slots: Vec<Option<Got>> = args.into_iter().map(Some).collect();
        slots.resize(slots.len().max(code.slots as usize), None);
        Some(Body { code, moves, slots, at: None, lines: String::new(), memo: HashMap::new(), same: HashMap::new(), names: 0 })
    }
    fn name(&mut self) -> String {
        self.names += 1;
        format!("v{}", self.names)
    }
    fn put(&mut self, text: String, kind: Kind) -> Got {
        if let Some(g) = self.same.get(&text) {
            return g.clone();
        }
        let name = self.name();
        let _ = writeln!(self.lines, "let {name} = {text};");
        let got = Got { text: name, kind, table: None };
        self.same.insert(text, got.clone());
        got
    }
    fn one(&mut self, text: String) -> Got {
        self.put(text, ONE)
    }
}

impl Speller<'_> {
    /// a function of the graph, for arguments of these kinds: what it is called here and what it gives
    fn function(&mut self, code: u32, kinds: Vec<Kind>) -> R<(String, Kind)> {
        if let Some(f) = self.done.get(&(code, kinds.clone())) {
            return Some(f.clone());
        }
        let c = self.g.codes[code as usize].clone();
        // one that calls itself has no counterpart
        if c.again || self.functions.len() > LONGEST { return None }
        let args = kinds.iter().enumerate().map(|(k, &kind)| Got { text: format!("p{k}"), kind, table: None }).collect();
        let mut b = Body::new(c.clone(), args)?;
        let y = self.value(&mut b, c.root)?;
        let y = self.whole(&mut b, y)?;
        let name = format!("f{}", self.done.len());
        let head: Vec<String> = kinds.iter().enumerate().map(|(k, kind)| format!("p{k}: {}", kind.text())).collect();
        let _ = writeln!(self.functions, "fn {name}({}) -> {} {{\n{}return {};\n}}", head.join(", "), y.kind.text(), b.lines, y.text);
        self.done.insert((code, kinds), (name.clone(), y.kind));
        Some((name, y.kind))
    }
    /// what doesn't hang on the place: the evaluator works it out, and it stands among the numbers, so that a slider doesn't make a new program
    fn known(&mut self, b: &mut Body, id: Id) -> R<Got> {
        let code = b.code.clone();
        let ty = code.tys[id as usize];
        let (wide, plain) = (wide_of(ty)?, code.nodes[id as usize].clone_num());
        if let Some(n) = plain {
            return Some(Got { text: literal(n), kind: ONE, table: None });
        }
        let g = &mut *self.g;
        let (base, ix, from, failed) = (g.base, g.ix, g.slots.len(), g.failed.take());
        g.slots.resize(from + code.slots as usize, Val::None);
        g.base = from;
        let v = g.val(&code, id);
        g.slots.truncate(from);
        (g.base, g.ix) = (base, ix);
        if std::mem::replace(&mut g.failed, failed).is_some() { return None }
        let from = self.numbers.len();
        if ty.is_list() {
            for k in 0..v.len() { self.numbers.extend(parts_of(&v.at(k), wide).iter().map(|x| *x as f32)) }
            return Some(Got { text: String::new(), kind: Kind { wide, row: Some(v.len()) }, table: Some(from) });
        }
        let global = if let Node::Global(d) = code.nodes[id as usize] { Some(d) } else { None };
        if let Some(name) = global.and_then(|d| self.once.get(&d)) {
            return Some(Got { text: name.clone(), kind: Kind { wide, row: None }, table: None });
        }
        self.numbers.extend(parts_of(&v, wide).iter().map(|x| *x as f32));
        let name = format!("g{from}");
        let kind = Kind { wide, row: None };
        let _ = writeln!(self.head, "var<private> {name}: {};", kind.text());
        let _ = writeln!(self.setup, "{name} = {};", self.read(from, wide));
        if let Some(d) = global { self.once.insert(d, name.clone()); }
        Some(Got { text: name, kind, table: None })
    }
    fn read(&self, from: usize, wide: usize) -> String {
        let all: Vec<String> = (0..wide).map(|k| format!("number({})", from + k)).collect();
        if wide == 1 { all[0].clone() } else { format!("vec{wide}f({})", all.join(", ")) }
    }
    /// a list among the numbers as one that can be handed on
    fn whole(&mut self, b: &mut Body, v: Got) -> R<Got> {
        let (Some(from), Some(n)) = (v.table, v.kind.row) else { return Some(v) };
        if n > LONGEST_ROW || n == 0 { return None }
        let all: Vec<String> = (0..n).map(|k| self.read(from + k * v.kind.wide, v.kind.wide)).collect();
        Some(b.put(format!("{}({})", v.kind.text(), all.join(", ")), v.kind))
    }
    /// element `at`, counted from 0, which is there
    fn element(&mut self, b: &mut Body, l: &Got, at: &str) -> Got {
        let w = l.kind.wide;
        let text = match l.table {
            Some(from) => { let all: Vec<String> = (0..w).map(|k| format!("number({} + {at} * {w})", from + k)).collect(); if w == 1 { all[0].clone() } else { format!("vec{w}f({})", all.join(", ")) } }
            // (an array that isn't in a variable can't be asked for just any element)
            None => {
                let key = format!("var {}", l.text);
                let name = match b.same.get(&key) {
                    Some(g) => g.text.clone(),
                    None => {
                        let name = b.name();
                        let _ = writeln!(b.lines, "var {name} = {};", l.text);
                        b.same.insert(key, Got { text: name.clone(), kind: l.kind, table: None });
                        name
                    }
                };
                format!("{name}[{at}]")
            }
        };
        b.put(text, Kind { wide: w, row: None })
    }
    fn num(&mut self, b: &mut Body, id: Id) -> R<String> {
        let v = self.value(b, id)?;
        (v.kind == ONE).then_some(v.text)
    }
    /// a value of so many numbers; a number among complex ones has nothing behind it
    fn many(&mut self, b: &mut Body, id: Id, wide: usize) -> R<String> {
        let v = self.value(b, id)?;
        if v.kind.row.is_some() { return None }
        if v.kind.wide == wide { Some(v.text) } else { None }
    }
    fn test(&mut self, b: &mut Body, id: Id) -> R<String> {
        let code = b.code.clone();
        Some(match &code.nodes[id as usize] {
            Node::Compare(op, x, y) => {
                let (x, y) = (self.num(b, *x)?, self.num(b, *y)?);
                match op { Cmp::Eq => format!("equal({x}, {y})"), Cmp::Lt => format!("less({x}, {y})"), Cmp::Gt => format!("less({y}, {x})"), Cmp::Le => format!("most({x}, {y})"), Cmp::Ge => format!("most({y}, {x})") }
            }
            Node::And(x, y) => format!("({} && {})", self.test(b, *x)?, self.test(b, *y)?),
            Node::Or(x, y) => format!("({} || {})", self.test(b, *x)?, self.test(b, *y)?),
            Node::Lazy(_, x) => self.test(b, *x)?,
            _ => return None,
        })
    }
    /// lines of their own: what is worked out there isn't known outside
    fn inside<T>(&mut self, b: &mut Body, act: impl FnOnce(&mut Self, &mut Body) -> R<T>) -> R<(String, T)> {
        let before = (std::mem::take(&mut b.lines), b.memo.clone(), b.same.clone(), b.slots.clone(), b.at.clone());
        let y = act(self, b)?;
        let lines = std::mem::replace(&mut b.lines, before.0);
        (b.memo, b.same, b.slots, b.at) = (before.1, before.2, before.3, before.4);
        Some((lines, y))
    }

    fn value(&mut self, b: &mut Body, id: Id) -> R<Got> {
        if let Some(v) = b.memo.get(&id) {
            return Some(v.clone());
        }
        let v = if b.moves[id as usize] { self.made(b, id)? } else { self.known(b, id)? };
        b.memo.insert(id, v.clone());
        Some(v)
    }
    fn made(&mut self, b: &mut Body, id: Id) -> R<Got> {
        let code = b.code.clone();
        let ty = code.tys[id as usize];
        let one = |w: usize| Kind { wide: w, row: None };
        Some(match &code.nodes[id as usize] {
            Node::Slot(s) => b.slots.get(*s as usize)?.clone()?,
            Node::Lazy(_, x) => {
                for n in code.beneath(*x, |n, _| b.memo.contains_key(&n)) {
                    self.value(b, n)?;
                }
                self.value(b, *x)?
            }
            Node::Element(s) => { let (l, at) = (b.slots.get(*s as usize)?.clone()?, b.at.clone()?); self.element(b, &l, &at) }
            Node::Un(op, a) => { let a = self.num(b, *a)?; b.one(un(*op, &a)) }
            Node::Bin(Bin::Pow, x, y) => {
                let a = self.num(b, *x)?;
                let text = self.power(b, &a, *y)?;
                b.one(text)
            }
            Node::Bin(op, x, y) => { let (x, y) = (self.num(b, *x)?, self.num(b, *y)?); b.one(bin(*op, &x, &y)?) }
            Node::If(q, x, y) => {
                let q = self.test(b, *q)?;
                let (one, a) = self.inside(b, |s, b| { let v = s.value(b, *x)?; s.whole(b, v) })?;
                let (two, c) = self.inside(b, |s, b| { let v = s.value(b, *y)?; s.whole(b, v) })?;
                if a.kind != c.kind { return None }
                let key = format!("{q} ? {one}{} : {two}{}", a.text, c.text);
                if let Some(v) = b.same.get(&key) { return Some(v.clone()) }
                let name = b.name();
                // (names go on counting, so that none inside is there twice)
                let _ = writeln!(b.lines, "var {name}: {};\nif ({q}) {{\n{one}{name} = {};\n}} else {{\n{two}{name} = {};\n}}", a.kind.text(), a.text, c.text);
                let got = Got { text: name, kind: a.kind, table: None };
                b.same.insert(key, got.clone());
                got
            }
            Node::Call(c, args) => self.call(b, id, *c, args)?,
            Node::MakePoint(x, y) => { let (x, y) = (self.num(b, *x)?, self.num(b, *y)?); b.put(format!("vec2f({x}, {y})"), one(2)) }
            Node::X(p) => { let p = self.many(b, *p, 2)?; b.one(format!("{p}.x")) }
            Node::Y(p) => { let p = self.many(b, *p, 2)?; b.one(format!("{p}.y")) }
            Node::PointAdd(x, y) => { let (x, y) = (self.many(b, *x, 2)?, self.many(b, *y, 2)?); b.put(format!("{x} + {y}"), one(2)) }
            Node::PointSub(x, y) => { let (x, y) = (self.many(b, *x, 2)?, self.many(b, *y, 2)?); b.put(format!("{x} - {y}"), one(2)) }
            Node::PointMul(x, k) => { let (x, k) = (self.many(b, *x, 2)?, self.num(b, *k)?); b.put(format!("{x} * {k}"), one(2)) }
            Node::PointDiv(x, k) => { let (x, k) = (self.many(b, *x, 2)?, self.num(b, *k)?); b.put(format!("vec2f(quotient({x}.x, {k}), quotient({x}.y, {k}))"), one(2)) }
            Node::Dot(x, y) => { let (x, y) = (self.many(b, *x, 2)?, self.many(b, *y, 2)?); b.one(format!("{x}.x * {y}.x + {x}.y * {y}.y")) }
            Node::Norm(x) => { let x = self.many(b, *x, 2)?; b.one(format!("long({x}.x, {x}.y)")) }
            Node::Far(x, y) => { let (x, y) = (self.many(b, *x, 2)?, self.many(b, *y, 2)?); b.one(format!("long({x}.x - {y}.x, {x}.y - {y}.y)")) }
            Node::MakeList(all) => {
                let all = all.iter().map(|&a| self.value(b, a)).collect::<R<Vec<Got>>>()?;
                let kind = all.first()?.kind;
                if all.len() > LONGEST_ROW || kind.row.is_some() || all.iter().any(|a| a.kind != kind) { return None }
                let kind = Kind { wide: kind.wide, row: Some(all.len()) };
                b.put(format!("{}({})", kind.text(), all.iter().map(|a| &a.text[..]).collect::<Vec<_>>().join(", ")), kind)
            }
            Node::Length(l) => { let l = self.value(b, *l)?; b.one(format!("{}.0", l.kind.row?)) }
            Node::At(l, i) => {
                let l = self.value(b, *l)?;
                let (n, i) = (l.kind.row?, self.num(b, *i)?);
                if n == 0 { return None }
                let at = b.one(format!("floor({i})")).text;
                let there = b.put(format!("i32(clamp({at} - 1.0, 0.0, {}.0))", n - 1), ONE).text;
                let y = self.element(b, &l, &there);
                let no = if y.kind.wide == 1 { "nan()".to_string() } else { format!("vec{}f(nan())", y.kind.wide) };
                b.put(format!("select({no}, {}, {at} >= 1.0 && {at} <= {n}.0)", y.text), y.kind)
            }
            Node::Map(m) => {
                let mut n = usize::MAX;
                let mut all = vec![];
                for (slot, l) in &m.sources { let l = self.value(b, *l)?; n = n.min(l.kind.row?); all.push((*slot, l)) }
                if n > LONGEST_ROW || n == 0 { return None }
                let (name, at) = (b.name(), b.name());
                let (lines, y) = self.inside(b, |s, b| {
                    for (slot, l) in all { *b.slots.get_mut(slot as usize)? = Some(l) }
                    b.at = Some(at.clone());
                    // (what was worked out for another element is another one's)
                    b.memo.clear();
                    s.value(b, m.body)
                })?;
                if y.kind.row.is_some() { return None }
                let kind = Kind { wide: y.kind.wide, row: Some(n) };
                let _ = writeln!(b.lines, "var {name}: {};\nfor (var {at} = 0; {at} < {n}; {at}++) {{\n{lines}{name}[{at}] = {};\n}}", kind.text(), y.text);
                Got { text: name, kind, table: None }
            }
            Node::Fold(how, l) => {
                let l = self.value(b, *l)?;
                let n = l.kind.row?;
                if n == 0 || l.kind.wide > 1 && !matches!(how, Fold::Total | Fold::Mean) || *how == Fold::Median { return None }
                let (name, at) = (b.name(), b.name());
                let first = self.element(b, &l, "0");
                let (lines, y) = self.inside(b, |s, b| Some(s.element(b, &l, &at)))?;
                let next = match how { Fold::Min => format!("smaller({name}, {})", y.text), Fold::Max => format!("larger({name}, {})", y.text), _ => format!("{name} + {}", y.text) };
                let _ = writeln!(b.lines, "var {name} = {};\nfor (var {at} = 1; {at} < {n}; {at}++) {{\n{lines}{name} = {next};\n}}", first.text);
                let all = Got { text: name, kind: y.kind, table: None };
                if *how == Fold::Mean { b.put(format!("{} / {n}.0", all.text), y.kind) } else { all }
            }
            Node::Big(run) if matches!(run.kind, Big::Sum | Big::Product) => {
                let (from, to) = (self.num(b, run.from)?, self.num(b, run.to)?);
                let (name, at) = (b.name(), b.name());
                let (lines, y) = self.inside(b, |s, b| {
                    *b.slots.get_mut(run.slot as usize)? = Some(Got { text: at.clone(), kind: ONE, table: None });
                    b.memo.clear();
                    s.value(b, run.body)
                })?;
                if y.kind != ONE { return None }
                let (start, sign) = if run.kind == Big::Sum { ("0.0", "+") } else { ("1.0", "*") };
                let _ = writeln!(b.lines, "var {name} = {start};\nif (undefined({from}) || undefined({to})) {{ {name} = nan(); }}\nfor (var {at} = nearest({from}); {at} <= nearest({to}); {at} += 1.0) {{\n{lines}{name} = {name} {sign} {};\n}}", y.text);
                Got { text: name, kind: ONE, table: None }
            }
            Node::Undefined => { let w = wide_of(ty)?; if ty.is_list() { return None } b.put(if w == 1 { "nan()".into() } else { format!("vec{w}f(nan())") }, one(w)) }
            Node::Extra(k, args) => {
                let name = crate::extra::ALL[*k].name;
                match (name, &args[..]) {
                    (" space", [x, y, z]) => { let v = [x, y, z].map(|a| self.num(b, *a)); let [Some(x), Some(y), Some(z)] = v else { return None }; b.put(format!("vec3f({x}, {y}, {z})"), one(3)) }
                    (" sx" | " sy" | " sz", [p]) => { let p = self.many(b, *p, 3)?; b.one(format!("{p}.{}", &name[2..])) }
                    (" s+s" | " s-s", [x, y]) => { let (x, y) = (self.many(b, *x, 3)?, self.many(b, *y, 3)?); b.put(format!("{x} {} {y}", &name[2..3]), one(3)) }
                    (" s*n", [x, k]) => { let (x, k) = (self.many(b, *x, 3)?, self.num(b, *k)?); b.put(format!("{x} * {k}"), one(3)) }
                    (" s/n", [x, k]) => { let (x, k) = (self.many(b, *x, 3)?, self.num(b, *k)?); b.put(format!("vec3f(quotient({x}.x, {k}), quotient({x}.y, {k}), quotient({x}.z, {k}))"), one(3)) }
                    (" s.s", [x, y]) => { let (x, y) = (self.many(b, *x, 3)?, self.many(b, *y, 3)?); b.one(format!("{x}.x * {y}.x + {x}.y * {y}.y + {x}.z * {y}.z")) }
                    (" sxs", [x, y]) => { let (x, y) = (self.many(b, *x, 3)?, self.many(b, *y, 3)?); b.put(format!("cross({x}, {y})"), one(3)) }
                    (" snorm", [x]) => { let x = self.many(b, *x, 3)?; b.one(format!("long({x}.x, long({x}.y, {x}.z))")) }
                    ("hypot", [x, y]) => { let (x, y) = (self.num(b, *x)?, self.num(b, *y)?); b.one(format!("long({x}, {y})")) }
                    _ => {
                        let own = crate::shade::OF_EXTRA.iter().find(|e| e.0 == name && e.1 as usize == args.len())?.2;
                        let all = args.iter().map(|&a| self.num(b, a)).collect::<R<Vec<String>>>()?;
                        b.one(format!("{own}({})", all.join(", ")))
                    }
                }
            }
            _ => return None,
        })
    }
    /// f(x), or f(f(f(x))) as a loop
    fn call(&mut self, b: &mut Body, id: Id, c: u32, args: &[Id]) -> R<Got> {
        let code = b.code.clone();
        let mut best = (0, 0, id);
        for k in 0..args.len() {
            let (mut n, mut at) = (0, id);
            loop {
                let Node::Call(d, own) = &code.nodes[plain(&code, at) as usize] else { break };
                if *d != c || !(0..args.len()).all(|j| j == k || alike(&code, own[j], args[j])) { break }
                n += 1;
                at = own[k];
            }
            if n > best.0 { best = (n, k, at) }
        }
        let (times, k, first) = best;
        if times < 2 {
            let mut given = vec![];
            for &a in args { let v = self.value(b, a)?; given.push(self.whole(b, v)?) }
            let (name, kind) = self.function(c, given.iter().map(|g| g.kind).collect())?;
            return Some(b.put(format!("{name}({})", given.iter().map(|g| &g.text[..]).collect::<Vec<_>>().join(", ")), kind));
        }
        let mut given = vec![];
        for (j, &a) in args.iter().enumerate() { let v = self.value(b, if j == k { first } else { a })?; given.push(self.whole(b, v)?) }
        let (name, kind) = self.function(c, given.iter().map(|g| g.kind).collect())?;
        if kind != given[k].kind { return None }
        let key = format!("{times} times {name}({}), {k}", given.iter().map(|g| &g.text[..]).collect::<Vec<_>>().join(", "));
        if let Some(v) = b.same.get(&key) { return Some(v.clone()) }
        let (v, i) = (b.name(), b.name());
        let all: Vec<&str> = given.iter().enumerate().map(|(j, g)| if j == k { &v[..] } else { &g.text[..] }).collect();
        let _ = writeln!(b.lines, "var {v} = {};\nfor (var {i} = 0; {i} < {times}; {i}++) {{ {v} = {name}({}); }}", given[k].text, all.join(", "));
        let got = Got { text: v, kind, table: None };
        b.same.insert(key, got.clone());
        Some(got)
    }
    fn power(&mut self, b: &mut Body, x: &str, y: Id) -> R<String> {
        let code = b.code.clone();
        // as a fraction, 1/3 has roots of negative numbers that 0.333 has not
        let known = match code.nodes[plain(&code, y) as usize] {
            Node::Num(n) => Some((n, true)),
            _ if !b.moves[y as usize] => {
                let g = &mut *self.g;
                let (base, from, failed) = (g.base, g.slots.len(), g.failed.take());
                g.slots.resize(from + code.slots as usize, Val::None);
                g.base = from;
                let v = g.val(&code, y);
                g.slots.truncate(from);
                g.base = base;
                if std::mem::replace(&mut g.failed, failed).is_some() { return None }
                Some((v.num(), false))
            }
            _ => None,
        };
        if let Some((n, true)) = known {
            if n.d == 1.0 && n.n.abs() <= 1024.0 {
                let (mut k, mut parts, mut square) = (n.n.abs() as u32, vec![], x.to_string());
                while k > 0 {
                    if k % 2 == 1 { parts.push(square.clone()) }
                    k /= 2;
                    if k > 0 { square = b.one(format!("{square} * {square}")).text }
                }
                let y = if parts.is_empty() { format!("(nothing_of({x}) + 1.0)") } else { parts.join(" * ") };
                return Some(if n.n < 0.0 { format!("quotient(1.0, {y})") } else { y });
            }
        }
        let e = self.num(b, y)?;
        Some(match known {
            Some((n, _)) if n.d != 1.0 && n.d != 0.0 && n.d % 2.0 != 0.0 => format!("odd_root({x}, {e}, {})", n.n % 2.0 != 0.0),
            _ => format!("power({x}, {e})"),
        })
    }
}
impl Node {
    fn clone_num(&self) -> Option<f64> {
        if let Node::Num(n) = self { Some(n.v()) } else { None }
    }
}

fn un(op: Un, a: &str) -> String {
    match op {
        Un::Neg => format!("-{a}"),
        Un::Floor => format!("floor({a})"),
        Un::Ceil => format!("ceil({a})"),
        Un::Abs => format!("abs({a})"),
        Un::Exp => format!("exp({a})"),
        Un::Log => format!("(ln({a}) * 0.4342944819032518)"),
        Un::Csc => format!("quotient(1.0, sine({a}))"),
        Un::Sec => format!("quotient(1.0, cosine({a}))"),
        Un::Cot => format!("quotient(cosine({a}), sine({a}))"),
        op => format!("{}({a})", match op {
            Un::Round => "nearest", Un::Sign => "direction", Un::Sqrt => "root", Un::Ln => "ln", Un::Sin => "sine", Un::Cos => "cosine", Un::Tan => "tangent", Un::Fact => "factorial",
            Un::Arcsin => "arcsine", Un::Arccos => "arccosine", Un::Arctan => "angle", Un::Sinh => "sinus_h", Un::Cosh => "cosinus_h", _ => "tangent_h",
        }),
    }
}
fn bin(op: Bin, a: &str, b: &str) -> Option<String> {
    Some(match op {
        Bin::Add => format!("{a} + {b}"),
        Bin::Sub if a == b => format!("nothing_of({a})"),
        Bin::Sub => format!("{a} - {b}"),
        Bin::Mul => format!("{a} * {b}"),
        Bin::Div => format!("quotient({a}, {b})"),
        Bin::LogBase => format!("quotient(ln({a}), ln({b}))"),
        Bin::Min => format!("smaller({a}, {b})"),
        Bin::Max => format!("larger({a}, {b})"),
        Bin::Mod => format!("rest({a}, {b})"),
        Bin::Arctan2 => format!("angle2({a}, {b})"),
        Bin::Gcd => format!("divisor({a}, {b})"),
        Bin::Lcm => format!("multiple({a}, {b})"),
        Bin::RoundTo => format!("nearest_to({a}, {b})"),
        Bin::Pow => return None,
    })
}
